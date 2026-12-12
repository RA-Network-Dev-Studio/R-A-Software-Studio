import React from "react";
import { createRoot } from "react-dom/client";
import { useStudioEngine } from "../src/hooks/useStudioEngine";

type Studio = ReturnType<typeof useStudioEngine>;
const studios: Partial<Record<"a" | "b", Studio>> = {};

function FirstEndpoint() {
  studios.a = useStudioEngine("Alice", "dark", "en");
  return null;
}

function SecondEndpoint() {
  studios.b = useStudioEngine("Bob", "dark", "en");
  return null;
}

function assert(condition: unknown, message: string): asserts condition {
  if (!condition) throw new Error(message);
}

async function until(predicate: () => boolean, label: string) {
  const deadline = performance.now() + 12_000;
  while (!predicate()) {
    if (performance.now() > deadline) throw new Error("Timed out waiting for " + label);
    await new Promise((resolve) => window.setTimeout(resolve, 30));
  }
}

async function assertFrames(streams: MediaStream[]) {
  const videos = streams.map((stream) => {
    const video = document.createElement("video");
    video.autoplay = true;
    video.muted = true;
    video.playsInline = true;
    video.srcObject = stream;
    document.body.appendChild(video);
    return video;
  });
  try {
    await until(() => videos.every((video) => video.readyState >= 2 && video.videoWidth > 0), "decoded camera and screen frames");
  } finally {
    videos.forEach((video) => { video.srcObject = null; video.remove(); });
  }
}

async function startMedia() {
  await studios.a!.rtc.startVoice();
  await until(() => Boolean(studios.a?.rtc.cameraAvailable && studios.b?.rtc.cameraAvailable), "camera capability exchange");
  await Promise.all([studios.a!.rtc.camera.startCamera(), studios.b!.rtc.camera.startCamera()]);
  await studios.a!.rtc.startScreenShare();
  await until(() => Boolean(studios.a?.rtc.camera.remoteStream && studios.b?.rtc.camera.remoteStream &&
    studios.a.rtc.camera.localStream && studios.b.rtc.camera.localStream &&
    studios.a.rtc.localScreenPreview && studios.b.rtc.remoteScreenStream), "two cameras and screen sharing");
  const a = studios.a!.rtc;
  const b = studios.b!.rtc;
  assert(b.camera.remoteStream !== b.remoteScreenStream, "Remote camera and screen should remain distinct");
  await assertFrames([a.camera.remoteStream!, b.camera.remoteStream!, b.remoteScreenStream!]);
  return [a.camera.localStream!.getVideoTracks()[0], b.camera.localStream!.getVideoTracks()[0], a.localScreenPreview!.getVideoTracks()[0]];
}

export async function verifyMediaRecovery({ ports, watchFolder, token }: { ports: number[]; watchFolder: string; token: string }) {
  const NativeSocket = window.WebSocket;
  const endpoints = ports.map((port) => ({ port, active: false }));
  window.WebSocket = class extends NativeSocket {
    constructor(url: string | URL) {
      const endpoint = endpoints.find((candidate) => !candidate.active);
      if (!endpoint) throw new Error("An unexpected extra local WebSocket was opened");
      const target = new URL(url);
      target.port = String(endpoint.port);
      super(target.href);
      endpoint.active = true;
      this.addEventListener("close", () => { endpoint.active = false; });
    }
  };
  Object.defineProperty(window, "studioBridge", { configurable: true, value: {
    getEngineToken: async () => token,
    selectFolder: async () => watchFolder,
    syncTrayState: () => {},
    onTrayAction: () => undefined,
  }});
  const restartEngine = (window as unknown as { testEngineRestart: () => Promise<void> }).testEngineRestart;
  const originalDisplayMedia = navigator.mediaDevices.getDisplayMedia;
  navigator.mediaDevices.getDisplayMedia = () => navigator.mediaDevices.getUserMedia({ video: true });
  const root = createRoot(document.body.appendChild(document.createElement("div")));
  root.render(<><FirstEndpoint /><SecondEndpoint /></>);
  try {
    await until(() => Boolean(studios.a?.engineOnline && studios.b?.engineOnline && studios.a.connectedPeer && studios.b.connectedPeer),
      "both authenticated engines and their peer connections");
    await studios.a!.selectWatchedFolder();
    studios.a!.updatePollInterval(20000);
    await until(() => studios.a?.watchedFolder === watchFolder, "acknowledged folder watch");

    const activeTracks = await startMedia();
    const restart = restartEngine();
    await until(() => !studios.a?.engineOnline && !studios.b?.connectedPeer, "visible disconnect after killing one engine");
    await until(() => activeTracks.every((track) => track.readyState === "ended"), "camera and screen capture release");
    assert(!studios.a!.rtc.voiceActive && !studios.a!.rtc.isSharingScreen, "Call state should be cleared after engine failure");

    await restart;
    await until(() => Boolean(studios.a?.engineOnline && studios.a.connectedPeer && studios.b?.connectedPeer &&
      studios.a.watchedFolder === watchFolder && studios.a.pollIntervalMs === 20000), "authenticated reconnect and restored settings");
    assert(!studios.a!.rtc.camera.localStream && !studios.b!.rtc.camera.localStream, "Cameras must stay off after recovery");

    await startMedia();
    studios.a!.rtc.stopScreenShare();
    await until(() => !studios.b?.rtc.remoteScreenStream, "only screen sharing to stop");
    assert(Boolean(studios.b!.rtc.camera.remoteStream), "Stopping screen sharing should leave camera video running");
    studios.a!.rtc.stopVoice();
    await until(() => !studios.b?.rtc.camera.remoteStream && !studios.b?.rtc.camera.localStream, "camera cleanup after ending the rebuilt call");
  } finally {
    root.unmount();
    navigator.mediaDevices.getDisplayMedia = originalDisplayMedia;
    window.WebSocket = NativeSocket;
  }
}
