import { useCallback, useEffect, useRef, useState } from "react";

export interface WebRTCSignalMessage {
  type: "WEBRTC_SIGNAL";
  signalType: "offer" | "answer" | "ice-candidate" | "hangup";
  mediaKind: "voice" | "screen";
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
  // Direct Tailscale IPv4 connectivity needs zero external STUN servers.
  iceServers: [],
};

export function useWebRTC({ sendSignal, selfHost }: UseWebRTCOptions) {
  const [voiceActive, setVoiceActive] = useState(false);
  const [micMuted, setMicMuted] = useState(false);
  const [isSharingScreen, setIsSharingScreen] = useState(false);
  const [remoteScreenStream, setRemoteScreenStream] = useState<MediaStream | null>(null);
  const [localScreenPreview, setLocalScreenPreview] = useState<MediaStream | null>(null);

  const pcRef = useRef<RTCPeerConnection | null>(null);
  const localAudioStreamRef = useRef<MediaStream | null>(null);
  const localScreenStreamRef = useRef<MediaStream | null>(null);
  const remoteAudioElRef = useRef<HTMLAudioElement | null>(null);

  const ensurePeerConnection = useCallback(
    (mediaKind: "voice" | "screen") => {
      if (pcRef.current) return pcRef.current;

      const pc = new RTCPeerConnection(RTC_CONFIG);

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
    localAudioStreamRef.current?.getTracks().forEach((track) => track.stop());
    localAudioStreamRef.current = null;
    setVoiceActive(false);
    setMicMuted(false);

    sendSignal({
      type: "WEBRTC_SIGNAL",
      signalType: "hangup",
      mediaKind: "voice",
      senderHost: selfHost,
      timestamp: Date.now(),
    });
  }, [sendSignal, selfHost]);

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
      stream.getTracks().forEach((track) => pc.addTrack(track, stream));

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
      setMicMuted(false);
    } catch (err) {
      console.error("[WebRTC] Failed to start voice capture:", err);
    }
  }, [ensurePeerConnection, sendSignal, selfHost]);

  const toggleMicMute = useCallback(() => {
    setMicMuted((prev) => {
      const next = !prev;
      if (localAudioStreamRef.current) {
        localAudioStreamRef.current.getAudioTracks().forEach((track) => {
          track.enabled = !next;
        });
      }
      return next;
    });
  }, []);

  const stopScreenShare = useCallback(() => {
    localScreenStreamRef.current?.getTracks().forEach((track) => track.stop());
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
  }, [sendSignal, selfHost]);

  const startScreenShare = useCallback(async () => {
    try {
      let stream: MediaStream;

      if (navigator.mediaDevices.getDisplayMedia) {
        stream = await navigator.mediaDevices.getDisplayMedia({
          video: { frameRate: 30 },
          audio: false,
        });
      } else if (window.studioBridge) {
        const sources = await window.studioBridge.getScreenSources();
        if (sources.length === 0) throw new Error("No screen sources available");
        stream = await navigator.mediaDevices.getUserMedia({
          audio: false,
          video: {
            mandatory: {
              chromeMediaSource: "desktop",
              chromeMediaSourceId: sources[0].id,
            },
          } as unknown as MediaTrackConstraints,
        });
      } else {
        throw new Error("Screen capture API not supported in this environment.");
      }

      localScreenStreamRef.current = stream;
      setLocalScreenPreview(stream);
      setIsSharingScreen(true);

      const videoTrack = stream.getVideoTracks()[0];
      if (videoTrack) {
        videoTrack.onended = () => stopScreenShare();
      }

      const pc = ensurePeerConnection("screen");
      stream.getTracks().forEach((track) => pc.addTrack(track, stream));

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
  }, [ensurePeerConnection, sendSignal, selfHost, stopScreenShare]);

  const handleIncomingSignal = useCallback(
    async (msg: WebRTCSignalMessage) => {
      if (msg.signalType === "hangup") {
        if (msg.mediaKind === "screen") {
          setRemoteScreenStream(null);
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
      localAudioStreamRef.current?.getTracks().forEach((t) => t.stop());
      localScreenStreamRef.current?.getTracks().forEach((t) => t.stop());
      pcRef.current?.close();
    };
  }, []);

  return {
    voiceActive,
    micMuted,
    isSharingScreen,
    remoteScreenStream,
    localScreenPreview,
    startVoice,
    stopVoice,
    toggleMicMute,
    startScreenShare,
    stopScreenShare,
    handleIncomingSignal,
  };
}
