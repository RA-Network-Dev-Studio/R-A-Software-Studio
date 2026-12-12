import React from "react";
import { createRoot } from "react-dom/client";
import { useWebRTC, type WebRTCSignalMessage } from "../src/hooks/useWebRTC";

type Call = ReturnType<typeof useWebRTC>;
const calls: Partial<Record<"a" | "b", Call>> = {};

function endpoint(name: "a" | "b", peerKey: string | undefined) {
  return function Endpoint() {
    calls[name] = useWebRTC({
      selfHost: name,
      peerKey,
      sendSignal: (message: WebRTCSignalMessage) => {
        const peer = name === "a" ? "b" : "a";
        window.setTimeout(() => void calls[peer]?.handleIncomingSignal(message), 0);
      },
    });
    return null;
  };
}

function assert(condition: unknown, message: string): asserts condition {
  if (!condition) throw new Error(message);
}

async function until(predicate: () => boolean, label: string) {
  const deadline = performance.now() + 15_000;
  while (!predicate()) {
    if (performance.now() > deadline) throw new Error(`Timed out waiting for ${label}`);
    await new Promise((resolve) => window.setTimeout(resolve, 30));
  }
}

function play(stream: MediaStream): HTMLVideoElement {
  const video = document.createElement("video");
  video.autoplay = true;
  video.muted = true;
  video.playsInline = true;
  video.srcObject = stream;
  document.body.appendChild(video);
  return video;
}

export async function testCameraCall(): Promise<void> {
  const root = createRoot(document.body.appendChild(document.createElement("div")));
  const A = endpoint("a", "b");
  const B = endpoint("b", "a");
  root.render(<><A /><B /></>);
  try {
    await until(() => Boolean(calls.a && calls.b), "both call endpoints");
    await calls.a!.camera.startCamera();
    assert(!calls.a!.camera.localStream, "Camera should stay off until a compatible call exists");

    await calls.a!.startVoice();
    await until(() => Boolean(calls.a?.cameraAvailable && calls.b?.cameraAvailable), "a compatible voice call");
    await Promise.all([calls.a!.camera.startCamera(), calls.b!.camera.startCamera()]);
    await until(() => Boolean(calls.a?.camera.localStream && calls.a.camera.remoteStream &&
      calls.b?.camera.localStream && calls.b.camera.remoteStream), "two-way camera streams");

    const firstTrack = calls.a!.camera.localStream!.getVideoTracks()[0];
    const secondTrack = calls.b!.camera.localStream!.getVideoTracks()[0];
    const settings = firstTrack.getSettings();
    assert(settings.width && settings.width <= 1280 && settings.height && settings.height <= 720,
      "Camera should stay within 720p");
    assert(settings.frameRate && settings.frameRate <= 24, "Camera should stay within 24 FPS");

    const firstVideo = play(calls.a!.camera.remoteStream!);
    const secondVideo = play(calls.b!.camera.remoteStream!);
    await until(() => [firstVideo, secondVideo].every((video) => video.readyState >= 2 && video.videoWidth > 0),
      "decoded video frames from both peers");
    firstVideo.remove();
    secondVideo.remove();

    const originalDisplayMedia = navigator.mediaDevices.getDisplayMedia;
    navigator.mediaDevices.getDisplayMedia = () => navigator.mediaDevices.getUserMedia({ video: true });
    try {
      await calls.a!.startScreenShare();
      await until(() => Boolean(calls.b?.remoteScreenStream), "screen sharing alongside the cameras");
      assert(calls.b!.remoteScreenStream !== calls.b!.camera.remoteStream, "Screen and camera must have separate streams");
      calls.a!.stopScreenShare();
      await until(() => !calls.b?.remoteScreenStream, "the screen share to end");
      assert(Boolean(calls.b!.camera.remoteStream), "Ending the screen share must not stop the camera");
    } finally {
      navigator.mediaDevices.getDisplayMedia = originalDisplayMedia;
    }

    calls.a!.camera.stopCamera();
    await until(() => !calls.b?.camera.remoteStream, "the other side to clear the stopped video");
    assert(firstTrack.readyState === "ended", "Turning the camera off should release its track");
    assert(secondTrack.readyState === "live" && calls.a!.voiceActive, "The other camera and voice must remain active");

    calls.a!.stopVoice();
    await until(() => secondTrack.readyState === "ended", "camera shutdown after ending the call");
    assert(!calls.b!.cameraAvailable, "The camera must be unavailable after hangup");
  } finally {
    root.unmount();
  }
}
