import { useCallback, useEffect, useRef, useState } from "react";
import { Language } from "../i18n/translations";
import {
  BoardCard,
  BoardColumnId,
  ChatMessage,
  FileActivityItem,
  PeerConnectionStatus,
  PeerInfo,
  SnapshotNotification,
  SnapshotRecord,
  SyncConflict,
  ThemeMode,
  VaultSnippet,
} from "../types/studio";
import { useWebRTC, WebRTCSignalMessage } from "./useWebRTC";
import { EngineRecovery } from "./engineRecovery";

const ENGINE_WS_URL = "ws://127.0.0.1:8765?role=ui";
const BOARD_STORAGE_KEY = "ra_studio_board_cards_v2";
const VAULT_STORAGE_KEY = "ra_studio_code_vault_v1";
const SNAPSHOTS_STORAGE_KEY = "ra_studio_snapshot_timeline_v1";

function loadJsonArray<T>(key: string): T[] {
  try {
    const raw = localStorage.getItem(key);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? (parsed as T[]) : [];
  } catch {
    return [];
  }
}

function loadSavedCards(): BoardCard[] {
  try {
    const raw = localStorage.getItem(BOARD_STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

function sanitizeOnlinePeers(list: PeerInfo[], selfIp?: string): PeerInfo[] {
  const seenIp = new Set<string>();
  const seenHost = new Set<string>();
  const result: PeerInfo[] = [];

  for (const p of list) {
    if (!p.online || !p.tailscaleIp) continue;
    if (selfIp && p.tailscaleIp === selfIp) continue;
    const hostLower = (p.hostName || "").trim().toLowerCase();
    if (!hostLower || hostLower.startsWith("device-of-shared") || hostLower === "unknown-node") {
      continue;
    }
    if (seenIp.has(p.tailscaleIp) || seenHost.has(hostLower)) continue;
    seenIp.add(p.tailscaleIp);
    seenHost.add(hostLower);
    result.push(p);
  }
  return result;
}

export function useStudioEngine(
  displayName: string,
  themeMode: ThemeMode,
  language: Language
) {
  const [socketOnline, setEngineOnline] = useState(false);
  const [engineReady, setEngineReady] = useState(false);
  const engineOnline = socketOnline && engineReady;
  const [pollIntervalMs, setPollIntervalMs] = useState<number>(10000);
  const [lowResourceMode, setLowResourceMode] = useState<boolean>(true);

  const [selfPeer, setSelfPeer] = useState<PeerInfo | null>(null);
  const [peers, setPeers] = useState<PeerInfo[]>([]);
  const [peerStatus, setPeerStatus] = useState<PeerConnectionStatus>("disconnected");
  const [connectedPeer, setConnectedPeer] = useState<PeerInfo | null>(null);
  const [popoutPeer, setPopoutPeer] = useState<PeerInfo | null>(null);

  const [watchedFolder, setWatchedFolder] = useState<string | null>(null);
  const [lastSnapshot, setLastSnapshot] = useState<SnapshotNotification | null>(null);

  const [cards, setCards] = useState<BoardCard[]>(() => loadSavedCards());
  const [activities, setActivities] = useState<FileActivityItem[]>([]);
  const [syncConflicts, setSyncConflicts] = useState<SyncConflict[]>([]);
  const [chatMessages, setChatMessages] = useState<ChatMessage[]>([]);
  const [vaultSnippets, setVaultSnippets] = useState<VaultSnippet[]>(() =>
    loadJsonArray<VaultSnippet>(VAULT_STORAGE_KEY)
  );
  const [snapshotHistory, setSnapshotHistory] = useState<SnapshotRecord[]>(() =>
    loadJsonArray<SnapshotRecord>(SNAPSHOTS_STORAGE_KEY)
  );
  const pendingSnapshotNoteRef = useRef<string>("");

  const wsRef = useRef<WebSocket | null>(null);
  const readyRef = useRef(false);
  const reconnectTimerRef = useRef<number | null>(null);
  const recoveryRef = useRef<EngineRecovery | null>(null);
  const recovery = recoveryRef.current ?? (recoveryRef.current = new EngineRecovery());
  const signalHandlerRef = useRef<(msg: WebRTCSignalMessage) => Promise<void>>(async () => {});

  const tailscaleConnected = Boolean(selfPeer?.online && selfPeer?.tailscaleIp);

  useEffect(() => {
    try {
      localStorage.setItem(BOARD_STORAGE_KEY, JSON.stringify(cards));
    } catch {
      // Ignore storage quota errors
    }
  }, [cards]);

  useEffect(() => {
    try {
      localStorage.setItem(VAULT_STORAGE_KEY, JSON.stringify(vaultSnippets));
    } catch {
      // Ignore storage quota errors
    }
  }, [vaultSnippets]);

  useEffect(() => {
    try {
      localStorage.setItem(SNAPSHOTS_STORAGE_KEY, JSON.stringify(snapshotHistory));
    } catch {
      // Ignore storage quota errors
    }
  }, [snapshotHistory]);

  const sendRaw = useCallback((payload: Record<string, unknown>) => {
    const ws = wsRef.current;
    if (readyRef.current && ws && ws.readyState === WebSocket.OPEN) {
      ws.send(JSON.stringify({ ...payload, timestamp: Date.now() }));
    }
  }, []);

  const rtc = useWebRTC({
    sendSignal: (signal) => sendRaw(signal as unknown as Record<string, unknown>),
    selfHost: displayName,
    peerKey: engineOnline && peerStatus === "connected" ? connectedPeer?.tailscaleIp : undefined,
  });

  useEffect(() => {
    signalHandlerRef.current = rtc.handleIncomingSignal;
  }, [rtc.handleIncomingSignal]);

  useEffect(() => {
    let cancelled = false;
    let engineToken: string | null = null;

    const connect = async () => {
      if (cancelled) return;
      if (!engineToken) {
        try {
          engineToken = (await window.studioBridge?.getEngineToken()) || null;
        } catch {
          engineToken = null;
        }
      }
      if (cancelled) return;
      if (!engineToken) {
        setEngineOnline(false);
        reconnectTimerRef.current = window.setTimeout(() => void connect(), 3000);
        return;
      }

      const ws = new WebSocket(ENGINE_WS_URL);
      wsRef.current = ws;

      ws.onopen = () => {
        if (cancelled) return;
        // Send the per-launch secret as the first frame, never in the URL.
        ws.send(JSON.stringify({ type: "UI_AUTH", token: engineToken }));
      };

      ws.onmessage = (event) => {
        if (cancelled || wsRef.current !== ws) return;
        try {
          const msg = JSON.parse(event.data as string);
          switch (msg.type) {
            case "ENGINE_HELLO":
              setEngineOnline(true);
              ws.send(JSON.stringify({ type: "PEER_LIST_REQUEST", timestamp: Date.now() }));
              if (msg.self) setSelfPeer(msg.self);
              if (msg.watchedFolder) setWatchedFolder(msg.watchedFolder);
              if (typeof msg.pollIntervalMs === "number") setPollIntervalMs(msg.pollIntervalMs);
              if (msg.connectedPeer) {
                setConnectedPeer(msg.connectedPeer);
                setPeerStatus("connected");
              }
              break;

            case "PEER_LIST_RESPONSE":
              if (msg.self) setSelfPeer(msg.self);
              setPeers(
                sanitizeOnlinePeers(
                  Array.isArray(msg.peers) ? msg.peers : [],
                  msg.self?.tailscaleIp
                )
              );
              break;

            case "PEER_ONLINE_EVENT":
              if (msg.peer) {
                const valid = sanitizeOnlinePeers([msg.peer as PeerInfo], selfPeer?.tailscaleIp);
                if (valid.length > 0) setPopoutPeer(valid[0]);
              }
              break;

            case "PEER_STATUS":
              setPeerStatus(msg.status);
              setConnectedPeer(msg.peer ?? null);
              if (msg.status === "connected") setPopoutPeer(null);
              break;

            case "WATCH_STATUS": {
              const folder = msg.active && typeof msg.folderPath === "string" ? msg.folderPath : null;
              recovery.confirmWatch(folder);
              setWatchedFolder(folder);
              break;
            }

            case "FILE_SYNC_EVENT":
              setActivities((prev) => [
                {
                  id: `evt-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
                  action: msg.action,
                  relativePath: msg.relativePath,
                  originHost: msg.originHost || "peer",
                  direction: msg.direction || "inbound",
                  timestamp: msg.timestamp || Date.now(),
                },
                ...prev.slice(0, 49),
              ]);
              break;

            case "SYNC_CONFLICT_EVENT":
              setSyncConflicts((prev) => [{
                relativePath: String(msg.relativePath || ""),
                localHash: String(msg.localHash || ""),
                remoteHash: String(msg.remoteHash || ""),
                originHost: String(msg.originHost || "peer"),
                detectedAt: Number(msg.detectedAt) || Date.now(),
              }, ...prev].slice(0, 50));
              break;

            case "SNAPSHOT_RESULT": {
              const snapTs = msg.timestamp || Date.now();
              setLastSnapshot({
                success: Boolean(msg.success),
                fileName: msg.fileName,
                filePath: msg.filePath,
                sizeBytes: msg.sizeBytes,
                error: msg.error,
                timestamp: snapTs,
              });
              if (msg.success && msg.fileName) {
                const note = pendingSnapshotNoteRef.current.trim();
                pendingSnapshotNoteRef.current = "";
                setSnapshotHistory((prev) => [
                  {
                    id: `snap-${snapTs}-${Math.random().toString(36).slice(2, 6)}`,
                    fileName: msg.fileName,
                    filePath: msg.filePath,
                    sizeBytes: msg.sizeBytes,
                    author: displayName,
                    note,
                    timestamp: snapTs,
                  },
                  ...prev.slice(0, 49),
                ]);
              }
              break;
            }

            case "WEBRTC_SIGNAL":
              void signalHandlerRef.current(msg as WebRTCSignalMessage);
              break;

            case "BOARD_SYNC":
              if (msg.action === "upsert" && msg.card) {
                setCards((prev) => {
                  const exists = prev.some((c) => c.id === msg.card.id);
                  return exists
                    ? prev.map((c) => (c.id === msg.card.id ? msg.card : c))
                    : [msg.card, ...prev];
                });
              } else if (msg.action === "delete" && msg.cardId) {
                setCards((prev) => prev.filter((c) => c.id !== msg.cardId));
              } else if (msg.action === "full-sync" && Array.isArray(msg.cards)) {
                setCards(msg.cards);
              }
              break;

            case "VAULT_SYNC":
              if (msg.action === "upsert" && msg.snippet) {
                setVaultSnippets((prev) => {
                  const exists = prev.some((s) => s.id === msg.snippet.id);
                  return exists
                    ? prev.map((s) => (s.id === msg.snippet.id ? msg.snippet : s))
                    : [msg.snippet, ...prev];
                });
              } else if (msg.action === "delete" && msg.snippetId) {
                setVaultSnippets((prev) => prev.filter((s) => s.id !== msg.snippetId));
              }
              break;

            case "CHAT_MESSAGE":
              setChatMessages((prev) => [
                ...prev.slice(-79),
                {
                  id: msg.id || `msg-${Date.now()}`,
                  sender: msg.sender || "peer",
                  text: msg.text || "",
                  codeSnippet: msg.codeSnippet,
                  language: msg.language,
                  timestamp: msg.timestamp || Date.now(),
                },
              ]);
              break;
          }
          if (msg.type === "ENGINE_HELLO") {
            readyRef.current = true;
            setEngineReady(true);
            const desired = recovery.onHello(msg.watchedFolder ?? null, msg.pollIntervalMs);
            if (desired.syncPollInterval && typeof desired.pollInterval === "number") {
              setPollIntervalMs(desired.pollInterval);
              sendRaw({ type: "ENGINE_CONFIG", pollIntervalMs: desired.pollInterval });
            }
            if (desired.restoreFolder) sendRaw({ type: "WATCH_FOLDER", folderPath: desired.restoreFolder });
          }
        } catch (err) {
          console.error("[RAStudio] Failed to parse engine message:", err);
        }
      };

      ws.onclose = () => {
        if (cancelled || wsRef.current !== ws) return;
        wsRef.current = null;
        readyRef.current = false;
        setEngineReady(false);
        setConnectedPeer(null);
        setPeerStatus("disconnected");
        setSelfPeer(null);
        setPeers([]);
        setPopoutPeer(null);
        setWatchedFolder(null);
        const firstRetry = recovery.nextFastRetry();
        if (firstRetry !== undefined) {
          setEngineOnline(false);
          reconnectTimerRef.current = window.setTimeout(() => void connect(), firstRetry);
          return;
        }
        setEngineOnline(false);
        reconnectTimerRef.current = window.setTimeout(() => void connect(), 3000);
      };

      ws.onerror = () => ws.close();
    };

    void connect();

    return () => {
      cancelled = true;
      readyRef.current = false;
      if (reconnectTimerRef.current) window.clearTimeout(reconnectTimerRef.current);
      wsRef.current?.close();
    };
  }, [recovery, sendRaw]);

  const updatePollInterval = useCallback(
    (ms: number) => {
      recovery.setPollInterval(ms);
      setPollIntervalMs(ms);
      sendRaw({ type: "ENGINE_CONFIG", pollIntervalMs: ms });
    },
    [recovery, sendRaw]
  );

  const refreshPeers = useCallback(() => {
    sendRaw({ type: "PEER_LIST_REQUEST" });
  }, [sendRaw]);

  const connectPeer = useCallback(
    (peer: PeerInfo) => {
      setPopoutPeer(null);
      setPeerStatus("connecting");
      sendRaw({
        type: "CONNECT_PEER",
        peerIp: peer.tailscaleIp,
        peerHostName: peer.displayName || peer.hostName,
        localDisplayName: displayName,
      });
    },
    [displayName, sendRaw]
  );

  const disconnectPeer = useCallback(() => {
    sendRaw({ type: "DISCONNECT_PEER" });
  }, [sendRaw]);

  const selectWatchedFolder = useCallback(async () => {
    const chosen = await window.studioBridge?.selectFolder();
    if (chosen) {
      sendRaw({ type: "WATCH_FOLDER", folderPath: chosen });
    }
  }, [sendRaw]);

  const createSnapshot = useCallback(
    (note?: string) => {
      pendingSnapshotNoteRef.current = note || "";
      sendRaw({ type: "SNAPSHOT_CREATE" });
    },
    [sendRaw]
  );

  const upsertVaultSnippet = useCallback(
    (snippet: VaultSnippet) => {
      setVaultSnippets((prev) => {
        const exists = prev.some((s) => s.id === snippet.id);
        return exists ? prev.map((s) => (s.id === snippet.id ? snippet : s)) : [snippet, ...prev];
      });
      sendRaw({ type: "VAULT_SYNC", action: "upsert", snippet, senderHost: displayName });
    },
    [displayName, sendRaw]
  );

  const deleteVaultSnippet = useCallback(
    (snippetId: string) => {
      setVaultSnippets((prev) => prev.filter((s) => s.id !== snippetId));
      sendRaw({ type: "VAULT_SYNC", action: "delete", snippetId, senderHost: displayName });
    },
    [displayName, sendRaw]
  );

  const updateSnapshotNote = useCallback((snapshotId: string, note: string) => {
    setSnapshotHistory((prev) =>
      prev.map((item) => (item.id === snapshotId ? { ...item, note } : item))
    );
  }, []);

  const upsertCard = useCallback(
    (card: BoardCard) => {
      setCards((prev) => {
        const exists = prev.some((c) => c.id === card.id);
        return exists ? prev.map((c) => (c.id === card.id ? card : c)) : [card, ...prev];
      });
      sendRaw({ type: "BOARD_SYNC", action: "upsert", card, senderHost: displayName });
    },
    [displayName, sendRaw]
  );

  const moveCard = useCallback(
    (cardId: string, targetColumn: BoardColumnId) => {
      setCards((prev) => {
        const found = prev.find((c) => c.id === cardId);
        if (!found || found.column === targetColumn) return prev;
        const updated: BoardCard = { ...found, column: targetColumn, updatedAt: Date.now() };
        sendRaw({ type: "BOARD_SYNC", action: "upsert", card: updated, senderHost: displayName });
        return prev.map((c) => (c.id === cardId ? updated : c));
      });
    },
    [displayName, sendRaw]
  );

  const deleteCard = useCallback(
    (cardId: string) => {
      setCards((prev) => prev.filter((c) => c.id !== cardId));
      sendRaw({ type: "BOARD_SYNC", action: "delete", cardId, senderHost: displayName });
    },
    [displayName, sendRaw]
  );

  const sendChatMessage = useCallback(
    (text: string, codeSnippet?: string, languageTag?: string) => {
      const msg: ChatMessage = {
        id: `msg-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
        sender: displayName,
        text,
        codeSnippet: codeSnippet?.trim() ? codeSnippet : undefined,
        language: languageTag || "ts",
        timestamp: Date.now(),
      };
      setChatMessages((prev) => [...prev.slice(-79), msg]);
      sendRaw({ type: "CHAT_MESSAGE", ...msg });
    },
    [displayName, sendRaw]
  );

  useEffect(() => {
    window.studioBridge?.syncTrayState({
      tailscaleConnected,
      engineOnline,
      selfHost: selfPeer?.hostName || "local-studio",
      displayName,
      language,
      themeMode,
      selfIp: selfPeer?.tailscaleIp || "Offline",
      connectedPeerHost: connectedPeer?.displayName || connectedPeer?.hostName || null,
      connectedPeerIp: connectedPeer?.tailscaleIp || null,
      micMuted: rtc.micMuted,
      voiceActive: rtc.voiceActive,
      watchedFolder,
      lastSnapshotName: lastSnapshot?.fileName || null,
    });
  }, [
    tailscaleConnected,
    engineOnline,
    selfPeer,
    displayName,
    language,
    themeMode,
    connectedPeer,
    rtc.micMuted,
    rtc.voiceActive,
    watchedFolder,
    lastSnapshot,
  ]);

  useEffect(() => {
    const unsubscribe = window.studioBridge?.onTrayAction((action) => {
      if (action === "toggle-mic") rtc.toggleMicMute();
      else if (action === "create-snapshot") createSnapshot();
    });
    return () => unsubscribe?.();
  }, [createSnapshot, rtc]);

  return {
    engineOnline,
    tailscaleConnected,
    pollIntervalMs,
    updatePollInterval,
    lowResourceMode,
    setLowResourceMode,
    selfPeer,
    peers,
    peerStatus,
    connectedPeer,
    popoutPeer,
    dismissPopout: () => setPopoutPeer(null),
    watchedFolder,
    lastSnapshot,
    cards,
    activities,
    syncConflicts,
    chatMessages,
    vaultSnippets,
    snapshotHistory,
    refreshPeers,
    connectPeer,
    disconnectPeer,
    selectWatchedFolder,
    createSnapshot,
    upsertCard,
    moveCard,
    deleteCard,
    sendChatMessage,
    upsertVaultSnippet,
    deleteVaultSnippet,
    updateSnapshotNote,
    rtc,
  };
}
