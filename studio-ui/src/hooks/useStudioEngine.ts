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
  ThemeMode,
} from "../types/studio";
import { useWebRTC, WebRTCSignalMessage } from "./useWebRTC";

const ENGINE_WS_URL = "ws://127.0.0.1:8765?role=ui";
const BOARD_STORAGE_KEY = "ra_studio_board_cards_v2";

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
  const [engineOnline, setEngineOnline] = useState(false);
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
  const [chatMessages, setChatMessages] = useState<ChatMessage[]>([]);

  const wsRef = useRef<WebSocket | null>(null);
  const reconnectTimerRef = useRef<number | null>(null);
  const signalHandlerRef = useRef<(msg: WebRTCSignalMessage) => Promise<void>>(async () => {});

  const tailscaleConnected = Boolean(selfPeer?.online && selfPeer?.tailscaleIp);

  useEffect(() => {
    try {
      localStorage.setItem(BOARD_STORAGE_KEY, JSON.stringify(cards));
    } catch {
      // Ignore storage quota errors
    }
  }, [cards]);

  const sendRaw = useCallback((payload: Record<string, unknown>) => {
    const ws = wsRef.current;
    if (ws && ws.readyState === WebSocket.OPEN) {
      ws.send(JSON.stringify({ ...payload, timestamp: Date.now() }));
    }
  }, []);

  const rtc = useWebRTC({
    sendSignal: (signal) => sendRaw(signal as unknown as Record<string, unknown>),
    selfHost: displayName,
  });

  useEffect(() => {
    signalHandlerRef.current = rtc.handleIncomingSignal;
  }, [rtc.handleIncomingSignal]);

  useEffect(() => {
    let cancelled = false;

    const connect = () => {
      if (cancelled) return;
      const ws = new WebSocket(ENGINE_WS_URL);
      wsRef.current = ws;

      ws.onopen = () => {
        if (cancelled) return;
        setEngineOnline(true);
        ws.send(JSON.stringify({ type: "PEER_LIST_REQUEST", timestamp: Date.now() }));
      };

      ws.onmessage = (event) => {
        try {
          const msg = JSON.parse(event.data as string);
          switch (msg.type) {
            case "ENGINE_HELLO":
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

            case "WATCH_STATUS":
              setWatchedFolder(msg.active ? msg.folderPath : null);
              break;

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

            case "SNAPSHOT_RESULT":
              setLastSnapshot({
                success: Boolean(msg.success),
                fileName: msg.fileName,
                filePath: msg.filePath,
                sizeBytes: msg.sizeBytes,
                error: msg.error,
                timestamp: msg.timestamp || Date.now(),
              });
              break;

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
        } catch (err) {
          console.error("[RAStudio] Failed to parse engine message:", err);
        }
      };

      ws.onclose = () => {
        if (cancelled) return;
        setEngineOnline(false);
        reconnectTimerRef.current = window.setTimeout(connect, 3000);
      };

      ws.onerror = () => ws.close();
    };

    connect();

    return () => {
      cancelled = true;
      if (reconnectTimerRef.current) window.clearTimeout(reconnectTimerRef.current);
      wsRef.current?.close();
    };
  }, []);

  const updatePollInterval = useCallback(
    (ms: number) => {
      setPollIntervalMs(ms);
      sendRaw({ type: "ENGINE_CONFIG", pollIntervalMs: ms });
    },
    [sendRaw]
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

  const createSnapshot = useCallback(() => {
    sendRaw({ type: "SNAPSHOT_CREATE" });
  }, [sendRaw]);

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
    chatMessages,
    refreshPeers,
    connectPeer,
    disconnectPeer,
    selectWatchedFolder,
    createSnapshot,
    upsertCard,
    moveCard,
    deleteCard,
    sendChatMessage,
    rtc,
  };
}
