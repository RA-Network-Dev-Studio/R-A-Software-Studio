import { useCallback, useEffect, useRef, useState } from "react";
import { useCallCamera } from "./useCallCamera";

export interface WebRTCSignalMessage {
  type: "WEBRTC_SIGNAL";
  signalType: "offer" | "answer" | "ice-candidate" | "hangup";
  mediaKind: "voice" | "screen";
  sdp?: RTCSessionDescriptionInit;
  candidate?: RTCIceCandidateInit;
  cameraSupported?: boolean;
  cameraId?: string;
  senderHost?: string;
  timestamp: number;
}

interface UseWebRTCOptions {
  sendSignal: (signal: WebRTCSignalMessage) => void;
  selfHost: string;
  peerKey?: string;
}

const RTC_CONFIG: RTCConfiguration = {
  // Public STUN servers let peers discover their NAT-facing addresses. Without
  // ICE servers, calls commonly fail when the two computers are on different networks.
  iceServers: [
    { urls: "stun:stun.l.google.com:19302" },
    { urls: "stun:stun.cloudflare.com:3478" },
  ],
  iceCandidatePoolSize: 8,
};

export function useWebRTC({ sendSignal, selfHost, peerKey }: UseWebRTCOptions) {
  const [voiceActive, setVoiceActive] = useState(false);
  const [callStartedAt, setCallStartedAt] = useState<number | null>(null);
  const [micMuted, setMicMuted] = useState(false);
  const [deafened, setDeafened] = useState(false);
  const [localSpeaking, setLocalSpeaking] = useState(false);
  const [isSharingScreen, setIsSharingScreen] = useState(false);
  const [remoteScreenStream, setRemoteScreenStream] = useState<MediaStream | null>(null);
  const [localScreenPreview, setLocalScreenPreview] = useState<MediaStream | null>(null);
  const [cameraPeer, setCameraPeer] = useState<string | null>(null);
  const [remoteVoice, setRemoteVoice] = useState(false);
  const cameraAvailable = Boolean(peerKey && cameraPeer === peerKey && (voiceActive || remoteVoice));
  const camera = useCallCamera({
    allowed: cameraAvailable,
    peerKey,
    sendSignal: (signal) => sendSignal({ ...signal, senderHost: selfHost }),
  });
  const { handleCameraSignal, resetCamera } = camera;

  useEffect(() => {
    setCameraPeer(null);
    setRemoteVoice(false);
  }, [peerKey]);

  const pcRef = useRef<RTCPeerConnection | null>(null);
  const pendingIceCandidatesRef = useRef<RTCIceCandidateInit[]>([]);
  const lastPeer = useRef(peerKey);
  const callGeneration = useRef(0);
  const localAudioStreamRef = useRef<MediaStream | null>(null);
  const localScreenStreamRef = useRef<MediaStream | null>(null);
  const remoteAudioElRef = useRef<HTMLAudioElement | null>(null);
  const vadCtxRef = useRef<AudioContext | null>(null);
  const vadTimerRef = useRef<number | null>(null);
  const deafenedRef = useRef(false);
  const vadNoiseFloorRef = useRef(0.008);
  const micMutedBeforeDeafenRef = useRef(false);

  const stopSpeakingMonitor = useCallback(() => {
    if (vadTimerRef.current !== null) {
      window.clearInterval(vadTimerRef.current);
      vadTimerRef.current = null;
    }
    if (vadCtxRef.current) {
      void vadCtxRef.current.close().catch(() => {});
      vadCtxRef.current = null;
    }
    setLocalSpeaking(false);
  }, []);

  const startSpeakingMonitor = useCallback(
    (stream: MediaStream) => {
      stopSpeakingMonitor();
      try {
        const AudioCtx =
          window.AudioContext ||
          (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
        const ctx = new AudioCtx();
        const source = ctx.createMediaStreamSource(stream);
        const analyser = ctx.createAnalyser();
        analyser.fftSize = 512;
        analyser.smoothingTimeConstant = 0.72;
        vadNoiseFloorRef.current = 0.008;
        source.connect(analyser);
        vadCtxRef.current = ctx;

        const buffer = new Uint8Array(analyser.fftSize);
        vadTimerRef.current = window.setInterval(() => {
          const track = stream.getAudioTracks()[0];
          if (!track || !track.enabled || track.readyState !== "live") {
            setLocalSpeaking(false);
            return;
          }
          analyser.getByteTimeDomainData(buffer);
          let energy = 0;
          for (let i = 0; i < buffer.length; i++) {
            const sample = (buffer[i] - 128) / 128;
            energy += sample * sample;
          }
          const rms = Math.sqrt(energy / buffer.length);
          const floor = vadNoiseFloorRef.current;
          if (rms < floor * 2.2) vadNoiseFloorRef.current = floor * 0.92 + rms * 0.08;
          const threshold = Math.max(0.018, vadNoiseFloorRef.current * 2.8);
          setLocalSpeaking(rms > threshold);
        }, 150);
      } catch {
        setLocalSpeaking(false);
      }
    },
    [stopSpeakingMonitor]
  );

  const applyMicTrackState = useCallback((muted: boolean) => {
    if (localAudioStreamRef.current) {
      localAudioStreamRef.current.getAudioTracks().forEach((track) => {
        track.enabled = !muted;
      });
    }
    if (muted) setLocalSpeaking(false);
  }, []);

  const applyRemoteAudioMuted = useCallback((muted: boolean) => {
    if (remoteAudioElRef.current) {
      remoteAudioElRef.current.muted = muted;
    }
  }, []);

  const cleanupPeerConnectionIfIdle = useCallback(() => {
    const hasAudio = Boolean(localAudioStreamRef.current);
    const hasScreen = Boolean(localScreenStreamRef.current);
    if (!hasAudio && !hasScreen && pcRef.current) {
      pcRef.current.ontrack = null;
      pcRef.current.onicecandidate = null;
      pcRef.current.onconnectionstatechange = null;
      pcRef.current.close();
      pcRef.current = null;
    }
  }, []);

  const ensurePeerConnection = useCallback(
    (mediaKind: "voice" | "screen") => {
      if (pcRef.current && pcRef.current.signalingState !== "closed") {
        return pcRef.current;
      }

      const pc = new RTCPeerConnection(RTC_CONFIG);
      pendingIceCandidatesRef.current = [];

      pc.onicecandidate = (event) => {
        if (event.candidate) {
          sendSignal({
            type: "WEBRTC_SIGNAL",
            signalType: "ice-candidate",
            mediaKind,
            candidate: event.candidate.toJSON(),
            senderHost: selfHost,
            timestamp: Date.now(),
          });
        }
      };

      pc.ontrack = (event) => {
        const [stream] = event.streams;
        if (!stream) return;

        if (event.track.kind === "video") {
          setRemoteScreenStream(stream);
          event.track.onended = () => setRemoteScreenStream(null);
        } else if (event.track.kind === "audio") {
          if (!remoteAudioElRef.current) {
            const audio = document.createElement("audio");
            audio.autoplay = true;
            remoteAudioElRef.current = audio;
          }
          remoteAudioElRef.current.srcObject = stream;
          remoteAudioElRef.current.muted = deafenedRef.current;
        }
      };

      pc.onconnectionstatechange = () => {
        if (pc.connectionState === "failed" || pc.connectionState === "closed") {
          setRemoteScreenStream(null);
          setCameraPeer(null);
          setRemoteVoice(false);
        }
      };

      pcRef.current = pc;
      return pc;
    },
    [sendSignal, selfHost]
  );

  const stopVoice = useCallback(() => {
    resetCamera();
    setCameraPeer(null);
    setRemoteVoice(false);
    stopSpeakingMonitor();
    localAudioStreamRef.current?.getTracks().forEach((track) => track.stop());
    localAudioStreamRef.current = null;
    setVoiceActive(false);
    setCallStartedAt(null);
    setMicMuted(false);
    setDeafened(false);
    deafenedRef.current = false;

    if (remoteAudioElRef.current) {
      remoteAudioElRef.current.srcObject = null;
    }

    sendSignal({
      type: "WEBRTC_SIGNAL",
      signalType: "hangup",
      mediaKind: "voice",
      senderHost: selfHost,
      timestamp: Date.now(),
    });

    cleanupPeerConnectionIfIdle();
  }, [cleanupPeerConnectionIfIdle, resetCamera, sendSignal, selfHost, stopSpeakingMonitor]);

  const startVoice = useCallback(async () => {
    const generation = callGeneration.current;
    try {
      const stream = await navigator.mediaDevices.getUserMedia({
        audio: {
          echoCancellation: { ideal: true },
          noiseSuppression: { ideal: true },
          autoGainControl: { ideal: true },
          channelCount: { ideal: 1 },
        },
        video: false,
      });

      if (generation !== callGeneration.current) {
        stream.getTracks().forEach((track) => track.stop());
        return;
      }
      localAudioStreamRef.current = stream;
      const pc = ensurePeerConnection("voice");
      stream.getTracks().forEach((track) => {
        track.enabled = !deafenedRef.current;
        pc.addTrack(track, stream);
      });

      const offer = await pc.createOffer();
      await pc.setLocalDescription(offer);

      sendSignal({
        type: "WEBRTC_SIGNAL",
        signalType: "offer",
        mediaKind: "voice",
        cameraSupported: true,
        sdp: offer,
        senderHost: selfHost,
        timestamp: Date.now(),
      });

      setVoiceActive(true);
      setCallStartedAt(Date.now());
      setMicMuted(deafenedRef.current);
      startSpeakingMonitor(stream);
    } catch (err) {
      console.error("[WebRTC] Failed to start voice capture:", err);
    }
  }, [ensurePeerConnection, sendSignal, selfHost, startSpeakingMonitor]);

  const toggleMicMute = useCallback(() => {
    setMicMuted((prev) => {
      const nextMuted = !prev;
      if (!nextMuted && deafenedRef.current) {
        deafenedRef.current = false;
        setDeafened(false);
        applyRemoteAudioMuted(false);
      }
      applyMicTrackState(nextMuted);
      return nextMuted;
    });
  }, [applyMicTrackState, applyRemoteAudioMuted]);

  const toggleDeafen = useCallback(() => {
    setDeafened((prev) => {
      const nextDeafened = !prev;
      deafenedRef.current = nextDeafened;
      applyRemoteAudioMuted(nextDeafened);

      if (nextDeafened) {
        setMicMuted((currMuted) => {
          micMutedBeforeDeafenRef.current = currMuted;
          applyMicTrackState(true);
          return true;
        });
      } else {
        const restoreMuted = micMutedBeforeDeafenRef.current;
        setMicMuted(restoreMuted);
        applyMicTrackState(restoreMuted);
      }
      return nextDeafened;
    });
  }, [applyMicTrackState, applyRemoteAudioMuted]);

  const stopScreenShare = useCallback(() => {
    localScreenStreamRef.current?.getTracks().forEach((track) => {
      track.onended = null;
      track.stop();
    });
    localScreenStreamRef.current = null;
    setLocalScreenPreview(null);
    setIsSharingScreen(false);

    sendSignal({
      type: "WEBRTC_SIGNAL",
      signalType: "hangup",
      mediaKind: "screen",
      senderHost: selfHost,
      timestamp: Date.now(),
    });

    cleanupPeerConnectionIfIdle();
  }, [cleanupPeerConnectionIfIdle, sendSignal, selfHost]);

  const startScreenShare = useCallback(
    async (selectedSourceId?: string) => {
      const generation = callGeneration.current;
      try {
        if (localScreenStreamRef.current) {
          localScreenStreamRef.current.getTracks().forEach((t) => t.stop());
          localScreenStreamRef.current = null;
        }

        let stream: MediaStream;

        if (selectedSourceId && window.studioBridge) {
          stream = await navigator.mediaDevices.getUserMedia({
            audio: false,
            video: {
              mandatory: {
                chromeMediaSource: "desktop",
                chromeMediaSourceId: selectedSourceId,
                maxFrameRate: 30,
                maxWidth: 1920,
                maxHeight: 1080,
              },
            } as unknown as MediaTrackConstraints,
          });
        } else if (navigator.mediaDevices.getDisplayMedia) {
          stream = await navigator.mediaDevices.getDisplayMedia({
            video: { frameRate: { ideal: 30, max: 30 } },
            audio: false,
          });
        } else {
          throw new Error("Screen capture API not supported in this environment.");
        }

        if (generation !== callGeneration.current) {
          stream.getTracks().forEach((track) => track.stop());
          return;
        }
        const videoTrack = stream.getVideoTracks()[0];
        if (!videoTrack) throw new Error("No video track captured.");

        localScreenStreamRef.current = stream;
        setLocalScreenPreview(stream);
        setIsSharingScreen(true);

        videoTrack.onended = () => stopScreenShare();

        const pc = ensurePeerConnection("screen");
        const existingVideoSender = pc.getSenders().find((s) => s.track?.kind === "video");
        if (existingVideoSender) {
          await existingVideoSender.replaceTrack(videoTrack);
        } else {
          pc.addTrack(videoTrack, stream);
        }

        const offer = await pc.createOffer();
        await pc.setLocalDescription(offer);

        sendSignal({
          type: "WEBRTC_SIGNAL",
          signalType: "offer",
          mediaKind: "screen",
          sdp: offer,
          senderHost: selfHost,
          timestamp: Date.now(),
        });
      } catch (err) {
        console.error("[WebRTC] Failed to share screen:", err);
      }
    },
    [ensurePeerConnection, sendSignal, selfHost, stopScreenShare]
  );

  const handleIncomingSignal = useCallback(
    async (msg: WebRTCSignalMessage) => {
      if (msg.cameraId !== undefined) {
        if (typeof msg.cameraId === "string") await handleCameraSignal({ ...msg, cameraId: msg.cameraId });
        return;
      }
      if (msg.signalType === "hangup") {
        if (msg.mediaKind === "screen") {
          setRemoteScreenStream(null);
        } else if (msg.mediaKind === "voice") {
          resetCamera();
          setCameraPeer(null);
          setRemoteVoice(false);
          if (remoteAudioElRef.current) remoteAudioElRef.current.srcObject = null;
        }
        return;
      }

      const pc = ensurePeerConnection(msg.mediaKind);

      try {
        if (msg.signalType === "offer" && msg.sdp) {
          await pc.setRemoteDescription(new RTCSessionDescription(msg.sdp));
          for (const candidate of pendingIceCandidatesRef.current.splice(0)) {
            try { await pc.addIceCandidate(new RTCIceCandidate(candidate)); }
            catch (candidateError) { console.warn("[WebRTC] Skipped queued ICE candidate:", candidateError); }
          }
          if (msg.mediaKind === "voice") {
            setRemoteVoice(true);
            setCameraPeer(msg.cameraSupported === true ? peerKey ?? null : null);
          }
          const answer = await pc.createAnswer();
          await pc.setLocalDescription(answer);
          sendSignal({
            type: "WEBRTC_SIGNAL",
            signalType: "answer",
            mediaKind: msg.mediaKind,
            cameraSupported: msg.mediaKind === "voice" ? true : undefined,
            sdp: answer,
            senderHost: selfHost,
            timestamp: Date.now(),
          });
        } else if (msg.signalType === "answer" && msg.sdp) {
          await pc.setRemoteDescription(new RTCSessionDescription(msg.sdp));
          for (const candidate of pendingIceCandidatesRef.current.splice(0)) {
            try { await pc.addIceCandidate(new RTCIceCandidate(candidate)); }
            catch (candidateError) { console.warn("[WebRTC] Skipped queued ICE candidate:", candidateError); }
          }
          if (msg.mediaKind === "voice") setCameraPeer(msg.cameraSupported === true ? peerKey ?? null : null);
        } else if (msg.signalType === "ice-candidate" && msg.candidate) {
          if (!pc.remoteDescription) pendingIceCandidatesRef.current.push(msg.candidate);
          else await pc.addIceCandidate(new RTCIceCandidate(msg.candidate));
        }
      } catch (err) {
        console.error("[WebRTC] Signal processing error:", err);
      }
    },
    [ensurePeerConnection, handleCameraSignal, peerKey, resetCamera, sendSignal, selfHost]
  );

  const clearCall = useCallback(() => {
    callGeneration.current++;
    stopSpeakingMonitor();
    resetCamera();
    localAudioStreamRef.current?.getTracks().forEach((track) => track.stop());
    localAudioStreamRef.current = null;
    localScreenStreamRef.current?.getTracks().forEach((track) => {
      track.onended = null;
      track.stop();
    });
    localScreenStreamRef.current = null;
    if (remoteAudioElRef.current) {
      remoteAudioElRef.current.srcObject = null;
      remoteAudioElRef.current = null;
    }
    if (pcRef.current) {
      pcRef.current.ontrack = null;
      pcRef.current.onicecandidate = null;
      pcRef.current.onconnectionstatechange = null;
      pcRef.current.close();
      pcRef.current = null;
    }
    pendingIceCandidatesRef.current = [];
    deafenedRef.current = false;
    micMutedBeforeDeafenRef.current = false;
    setVoiceActive(false);
    setCallStartedAt(null);
    setMicMuted(false);
    setDeafened(false);
    setIsSharingScreen(false);
    setLocalScreenPreview(null);
    setRemoteScreenStream(null);
  }, [resetCamera, stopSpeakingMonitor]);

  useEffect(() => {
    if (lastPeer.current && lastPeer.current !== peerKey) clearCall();
    lastPeer.current = peerKey;
  }, [clearCall, peerKey]);

  useEffect(() => clearCall, [clearCall]);

  return {
    voiceActive,
    callStartedAt,
    micMuted,
    deafened,
    localSpeaking,
    isSharingScreen,
    remoteScreenStream,
    localScreenPreview,
    camera,
    cameraAvailable,
    startVoice,
    stopVoice,
    toggleMicMute,
    toggleDeafen,
    startScreenShare,
    stopScreenShare,
    handleIncomingSignal,
  };
}
