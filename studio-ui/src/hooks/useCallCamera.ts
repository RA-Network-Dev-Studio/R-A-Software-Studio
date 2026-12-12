import { useCallback, useEffect, useRef, useState } from "react";
import { CAMERA_CONSTRAINTS, CameraLink, type CameraSignal } from "./cameraLink";

interface CameraOptions {
  allowed: boolean;
  peerKey?: string;
  sendSignal: (signal: CameraSignal) => void;
}

const CAMERA_ID = /^[a-f0-9-]{36}$/i;

function releaseStream(stream: MediaStream | null): void {
  stream?.getTracks().forEach((track) => {
    track.onended = null;
    track.stop();
  });
}

export function useCallCamera({ allowed, peerKey, sendSignal }: CameraOptions) {
  const [localStream, setLocalStream] = useState<MediaStream | null>(null);
  const [remoteStream, setRemoteStream] = useState<MediaStream | null>(null);
  const [starting, setStarting] = useState(false);
  const [error, setError] = useState(false);
  const outgoing = useRef<CameraLink | null>(null);
  const incoming = useRef<CameraLink | null>(null);
  const capture = useRef<MediaStream | null>(null);
  const request = useRef<symbol | null>(null);
  const signalRef = useRef(sendSignal);
  signalRef.current = sendSignal;

  const stopCamera = useCallback((notifyPeer = true) => {
    request.current = null;
    outgoing.current?.close(notifyPeer);
    releaseStream(capture.current);
    capture.current = null;
    setLocalStream(null);
    setStarting(false);
    setError(false);
  }, []);

  const resetCamera = useCallback(() => {
    stopCamera(false);
    incoming.current?.close(false);
    setRemoteStream(null);
  }, [stopCamera]);

  useEffect(() => {
    if (!allowed) resetCamera();
  }, [allowed, resetCamera]);

  useEffect(() => resetCamera, [peerKey, resetCamera]);

  const startCamera = useCallback(async () => {
    if (!allowed || request.current || outgoing.current) return;
    const opening = Symbol();
    request.current = opening;
    setStarting(true);
    setError(false);

    try {
      const stream = await navigator.mediaDevices.getUserMedia(CAMERA_CONSTRAINTS);
      if (request.current !== opening) {
        releaseStream(stream);
        return;
      }
      capture.current = stream;
      const track = stream.getVideoTracks()[0];
      if (!track) throw new Error("No camera track was returned");
      track.contentHint = "motion";

      const link = new CameraLink(crypto.randomUUID(), (signal) => signalRef.current(signal), () => {}, (failed) => {
        if (outgoing.current !== link) return;
        outgoing.current = null;
        request.current = null;
        releaseStream(capture.current);
        capture.current = null;
        setLocalStream(null);
        setStarting(false);
        setError(failed);
      });
      outgoing.current = link;
      track.onended = () => link.close(true);
      await link.offer(track, stream);
      if (outgoing.current === link) setLocalStream(stream);
    } catch (cause) {
      if (request.current !== opening) return;
      console.warn("[Camera] Unable to start video:", cause);
      stopCamera();
      setError(true);
    } finally {
      if (request.current === opening) {
        request.current = null;
        setStarting(false);
      }
    }
  }, [allowed, stopCamera]);

  const handleCameraSignal = useCallback(async (signal: CameraSignal): Promise<void> => {
    if (!allowed || signal.mediaKind !== "voice" || !CAMERA_ID.test(signal.cameraId)) return;

    let link = outgoing.current?.id === signal.cameraId ? outgoing.current
      : incoming.current?.id === signal.cameraId ? incoming.current : null;

    try {
      if (signal.signalType === "offer" && signal.sdp?.type === "offer") {
        if (link) return;
        incoming.current?.close(false);
        const receiver: CameraLink = new CameraLink(signal.cameraId, (reply) => signalRef.current(reply), setRemoteStream, (failed) => {
          if (incoming.current !== receiver) return;
          incoming.current = null;
          setRemoteStream(null);
          if (failed) setError(true);
        });
        incoming.current = receiver;
        link = receiver;
        await receiver.acceptOffer(signal.sdp);
      } else if (link && signal.signalType === "answer" && signal.sdp?.type === "answer" && link === outgoing.current) {
        await link.acceptAnswer(signal.sdp);
      } else if (link && signal.signalType === "ice-candidate" && signal.candidate) {
        await link.addCandidate(signal.candidate);
      } else if (link && signal.signalType === "hangup") {
        link.close(false);
      }
    } catch (cause) {
      console.warn("[Camera] Signaling did not complete:", cause);
      if (signal.signalType !== "ice-candidate") link?.close(true, true);
    }
  }, [allowed]);

  return { localStream, remoteStream, starting, error, startCamera, stopCamera, resetCamera, handleCameraSignal };
}
