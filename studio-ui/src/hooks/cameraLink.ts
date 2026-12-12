import type { WebRTCSignalMessage } from "./useWebRTC";

// Camera sessions travel through the existing voice signaling relay after both clients advertise support.
export type CameraSignal = WebRTCSignalMessage & { cameraId: string };
type SendCameraSignal = (signal: CameraSignal) => void;

export const CAMERA_CONSTRAINTS: MediaStreamConstraints = {
  audio: false,
  video: {
    width: { ideal: 1280, max: 1280 },
    height: { ideal: 720, max: 720 },
    frameRate: { ideal: 24, max: 24 },
    facingMode: { ideal: "user" },
  },
};

const MAX_PENDING_CANDIDATES = 64;
const CONNECT_TIMEOUT_MS = 15_000;

export class CameraLink {
  private readonly pc = new RTCPeerConnection({ iceServers: [] });
  private readonly outgoingCandidates: RTCIceCandidateInit[] = [];
  private readonly incomingCandidates: RTCIceCandidateInit[] = [];
  private timeout: number;
  private announced = false;
  private closed = false;

  constructor(
    readonly id: string,
    private readonly send: SendCameraSignal,
    private readonly onStream: (stream: MediaStream) => void,
    private readonly onClose: (failed: boolean) => void,
  ) {
    this.timeout = window.setTimeout(() => this.close(true, true), CONNECT_TIMEOUT_MS);
    this.pc.onicecandidate = ({ candidate }) => {
      if (!candidate || this.closed) return;
      const value = candidate.toJSON();
      if (this.announced) this.emit("ice-candidate", { candidate: value });
      else if (this.outgoingCandidates.length < MAX_PENDING_CANDIDATES) this.outgoingCandidates.push(value);
    };
    this.pc.ontrack = ({ track, streams }) => {
      if (track.kind !== "video" || this.closed) return;
      track.onended = () => this.close(false);
      this.onStream(streams[0] ?? new MediaStream([track]));
    };
    this.pc.onconnectionstatechange = () => {
      if (this.pc.connectionState === "connected") {
        window.clearTimeout(this.timeout);
      } else if (this.pc.connectionState === "disconnected") {
        window.clearTimeout(this.timeout);
        this.timeout = window.setTimeout(() => this.close(true, true), CONNECT_TIMEOUT_MS);
      } else if (this.pc.connectionState === "failed") {
        this.close(true, true);
      }
    };
  }

  async offer(track: MediaStreamTrack, stream: MediaStream): Promise<void> {
    this.pc.addTransceiver(track, {
      direction: "sendonly",
      streams: [stream],
      sendEncodings: [{ maxBitrate: 1_500_000, maxFramerate: 24 }],
    });
    await this.publishDescription(await this.pc.createOffer(), "offer");
  }

  async acceptOffer(sdp: RTCSessionDescriptionInit): Promise<void> {
    await this.setRemoteDescription(sdp);
    if (this.closed) return;
    await this.publishDescription(await this.pc.createAnswer(), "answer");
  }

  async acceptAnswer(sdp: RTCSessionDescriptionInit): Promise<void> {
    await this.setRemoteDescription(sdp);
  }

  async addCandidate(candidate: RTCIceCandidateInit): Promise<void> {
    if (this.closed) return;
    if (this.pc.remoteDescription) {
      await this.pc.addIceCandidate(candidate);
    } else if (this.incomingCandidates.length < MAX_PENDING_CANDIDATES) {
      this.incomingCandidates.push(candidate);
    }
  }

  close(notifyPeer: boolean, failed = false): void {
    if (this.closed) return;
    this.closed = true;
    window.clearTimeout(this.timeout);
    this.pc.onicecandidate = null;
    this.pc.ontrack = null;
    this.pc.onconnectionstatechange = null;
    this.pc.close();
    if (notifyPeer && this.announced) this.emit("hangup");
    this.onClose(failed);
  }

  private async setRemoteDescription(description: RTCSessionDescriptionInit): Promise<void> {
    await this.pc.setRemoteDescription(description);
    for (const candidate of this.incomingCandidates.splice(0)) {
      if (this.closed) break;
      await this.pc.addIceCandidate(candidate);
    }
  }

  private async publishDescription(sdp: RTCSessionDescriptionInit, signalType: "offer" | "answer"): Promise<void> {
    if (this.closed) return;
    await this.pc.setLocalDescription(sdp);
    if (this.closed) return;
    this.emit(signalType, { sdp });
    this.announced = true;
    for (const candidate of this.outgoingCandidates.splice(0)) {
      this.emit("ice-candidate", { candidate });
    }
  }

  private emit(signalType: CameraSignal["signalType"], fields: Pick<CameraSignal, "sdp" | "candidate"> = {}): void {
    this.send({
      type: "WEBRTC_SIGNAL",
      signalType,
      mediaKind: "voice",
      cameraId: this.id,
      timestamp: Date.now(),
      ...fields,
    });
  }
}
