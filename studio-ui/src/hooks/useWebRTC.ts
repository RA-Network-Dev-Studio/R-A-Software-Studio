import { useCallback, useEffect, useRef, useState } from "react";

export interface WebRTCSignalMessage {
  type: "WEBRTC_SIGNAL";
  signalType: "offer" | "answer" | "ice-candidate" | "hangup";
  mediaKind: "voice" | "screen" | "camera";
  sdp?: RTCSessionDescriptionInit;
  candidate?: RTCIceCandidateInit;
  senderHost?: string;
  timestamp: number;
}

interface UseWebRTCOptions {
  sendSignal: (signal: WebRTCSignalMessage) => void;
  selfHost: string;
}

const RTC_CONFIG: RTCConfiguration = {
  iceServers: [],
};

export function useWebRTC({ sendSignal, selfHost }: UseWebRTCOptions) {
  const [voiceActive, setVoiceActive] = useState(false);
  const [callStartedAt, setCallStartedAt] = useState<number | null>(null);
  const [micMuted, setMicMuted] = useState(false);
  const [deafened, setDeafened] = useState(false);
  const [localSpeaking, setLocalSpeaking] = useState(false);
  const [isSharingScreen, setIsSharingScreen] = useState(false);
  const [remoteScreenStream, setRemoteScreenStream] = useState<MediaStream | null>(null);
  const [localScreenPreview, setLocalScreenPreview] = useState<MediaStream | null>(null);
  const [cameraActive, setCameraActive] = useState(false);
  const [remoteCameraStream, setRemoteCameraStream] = useState<MediaStream | null>(null);
  const [localCameraPreview, setLocalCameraPreview] = useState<MediaStream | null>(null);

  const pcRef = useRef<RTCPeerConnection | null>(null);
  const localAudioStreamRef = useRef<MediaStream | null>(null);
  const localScreenStreamRef = useRef<MediaStream | null>(null);
  const localCameraStreamRef = useRef<MediaStream | null>(null);
  const activeMediaKindRef = useRef<"voice" | "screen" | "camera">("voice");
  const screenSenderRef = useRef<RTCRtpSender | null>(null);
  const cameraSenderRef = useRef<RTCRtpSender | null>(null);
  const remoteAudioElRef = useRef<HTMLAudioElement | null>(null);
  const vadCtxRef = useRef<AudioContext | null>(null);
  const vadTimerRef = useRef<number | null>(null);
  const deafenedRef = useRef(false);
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
        analyser.fftSize = 256;
        source.connect(analyser);
        vadCtxRef.current = ctx;

        const buffer = new Uint8Array(analyser.frequencyBinCount);
        vadTimerRef.current = window.setInterval(() => {
          const track = stream.getAudioTracks()[0];
          if (!track || !track.enabled || track.readyState !== "live") {
            setLocalSpeaking(false);
            return;
          }
          analyser.getByteFrequencyData(buffer);
          let sum = 0;
          for (let i = 0; i < buffer.length; i++) sum += buffer[i];
          const avg = sum / buffer.length;
          setLocalSpeaking(avg > 14);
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
    const hasCamera = Boolean(localCameraStreamRef.current);
    if (!hasAudio && !hasScreen && !hasCamera && pcRef.current) {
      pcRef.current.ontrack = null;
      pcRef.current.onicecandidate = null;
      pcRef.current.onconnectionstatechange = null;
      pcRef.current.close();
      pcRef.current = null;
    }
  }, []);

  const ensurePeerConnection = useCallback(
    (mediaKind: "voice" | "screen" | "camera") => {
      activeMediaKindRef.current = mediaKind;
      if (pcRef.current && pcRef.current.signalingState !== "closed") {
        return pcRef.current;
      }

      const pc = new RTCPeerConnection(RTC_CONFIG);
      pc.onicecandidate = (event) => {
        if (event.candidate) {
          sendSignal({
            type: "WEBRTC_SIGNAL",
            signalType: "ice-candidate",
            mediaKind: activeMediaKindRef.current,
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
          if (activeMediaKindRef.current === "camera") {
            setRemoteCameraStream(stream);
            event.track.onended = () => setRemoteCameraStream(null);
          } else {
            setRemoteScreenStream(stream);
            event.track.onended = () => setRemoteScreenStream(null);
          }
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
        }
      };

      pcRef.current = pc;
      return pc;
    },
    [sendSignal, selfHost]
  );

  const stopVoice = useCallback(() => {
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
  }, [cleanupPeerConnectionIfIdle, sendSignal, selfHost, stopSpeakingMonitor]);

  const startVoice = useCallback(async () => {
    try {
      const stream = await navigator.mediaDevices.getUserMedia({
        audio: {
          echoCancellation: true,
          noiseSuppression: true,
          autoGainControl: true,
        },
        video: false,
      });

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
    if (screenSenderRef.current) void screenSenderRef.current.replaceTrack(null).catch(() => {});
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

        const videoTrack = stream.getVideoTracks()[0];
        if (!videoTrack) throw new Error("No video track captured.");

        localScreenStreamRef.current = stream;
        setLocalScreenPreview(stream);
        setIsSharingScreen(true);

        videoTrack.onended = () => stopScreenShare();

        const pc = ensurePeerConnection("screen");
        if (screenSenderRef.current) {
          await screenSenderRef.current.replaceTrack(videoTrack);
        } else {
          screenSenderRef.current = pc.addTrack(videoTrack, stream);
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

  const stopCamera = useCallback(() => {
    localCameraStreamRef.current?.getTracks().forEach((track) => { track.onended = null; track.stop(); });
    localCameraStreamRef.current = null;
    if (cameraSenderRef.current) void cameraSenderRef.current.replaceTrack(null).catch(() => {});
    setLocalCameraPreview(null);
    setCameraActive(false);
    setRemoteCameraStream(null);
    sendSignal({ type: "WEBRTC_SIGNAL", signalType: "hangup", mediaKind: "camera", senderHost: selfHost, timestamp: Date.now() });
    cleanupPeerConnectionIfIdle();
  }, [cleanupPeerConnectionIfIdle, sendSignal, selfHost]);

  const startCamera = useCallback(async () => {
    try {
      if (!navigator.mediaDevices?.getUserMedia) throw new Error("Camera capture is unavailable in this environment.");
      const stream = await navigator.mediaDevices.getUserMedia({
        audio: false,
        video: { facingMode: "user", width: { ideal: 1280 }, height: { ideal: 720 }, frameRate: { ideal: 24, max: 30 } },
      });
      const track = stream.getVideoTracks()[0];
      if (!track) throw new Error("No camera video track was captured.");
      localCameraStreamRef.current = stream;
      setLocalCameraPreview(stream);
      setCameraActive(true);
      activeMediaKindRef.current = "camera";
      track.onended = () => stopCamera();
      const pc = ensurePeerConnection("camera");
      if (cameraSenderRef.current) await cameraSenderRef.current.replaceTrack(track);
      else cameraSenderRef.current = pc.addTrack(track, stream);
      const offer = await pc.createOffer();
      await pc.setLocalDescription(offer);
      sendSignal({ type: "WEBRTC_SIGNAL", signalType: "offer", mediaKind: "camera", sdp: offer, senderHost: selfHost, timestamp: Date.now() });
    } catch (error) {
      localCameraStreamRef.current?.getTracks().forEach((track) => track.stop());
      localCameraStreamRef.current = null;
      setLocalCameraPreview(null);
      setCameraActive(false);
      console.error("[WebRTC] Failed to start camera:", error);
    }
  }, [ensurePeerConnection, sendSignal, selfHost, stopCamera]);

  const handleIncomingSignal = useCallback(
    async (msg: WebRTCSignalMessage) => {
      if (msg.signalType === "hangup") {
        if (msg.mediaKind === "camera") {
          setRemoteCameraStream(null);
        } else if (msg.mediaKind === "screen") {
          setRemoteScreenStream(null);
        } else if (msg.mediaKind === "voice" && remoteAudioElRef.current) {
          remoteAudioElRef.current.srcObject = null;
        }
        return;
      }

      const pc = ensurePeerConnection(msg.mediaKind);

      try {
        if (msg.signalType === "offer" && msg.sdp) {
          await pc.setRemoteDescription(new RTCSessionDescription(msg.sdp));
          const answer = await pc.createAnswer();
          await pc.setLocalDescription(answer);
          sendSignal({
            type: "WEBRTC_SIGNAL",
            signalType: "answer",
            mediaKind: msg.mediaKind,
            sdp: answer,
            senderHost: selfHost,
            timestamp: Date.now(),
          });
        } else if (msg.signalType === "answer" && msg.sdp) {
          await pc.setRemoteDescription(new RTCSessionDescription(msg.sdp));
        } else if (msg.signalType === "ice-candidate" && msg.candidate) {
          await pc.addIceCandidate(new RTCIceCandidate(msg.candidate));
        }
      } catch (err) {
        console.error("[WebRTC] Signal processing error:", err);
      }
    },
    [ensurePeerConnection, sendSignal, selfHost]
  );

  useEffect(() => {
    return () => {
      stopSpeakingMonitor();
      localAudioStreamRef.current?.getTracks().forEach((t) => t.stop());
      localScreenStreamRef.current?.getTracks().forEach((t) => t.stop());
      localCameraStreamRef.current?.getTracks().forEach((t) => t.stop());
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
    };
  }, [stopSpeakingMonitor]);

  return {
    voiceActive,
    callStartedAt,
    micMuted,
    deafened,
    localSpeaking,
    isSharingScreen,
    remoteScreenStream,
    localScreenPreview,
    cameraActive,
    remoteCameraStream,
    localCameraPreview,
    startCamera,
    stopCamera,
    startVoice,
    stopVoice,
    toggleMicMute,
    toggleDeafen,
    startScreenShare,
    stopScreenShare,
    handleIncomingSignal,
  };
}
