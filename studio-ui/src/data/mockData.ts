import { PeerInfo } from "../types/studio";

export const MOCK_SELF_PEER: PeerInfo = {
  id: "self-local",
  hostName: "local-workstation",
  dnsName: "local-workstation.tailnet.ts.net",
  tailscaleIp: "100.64.12.10",
  os: "windows",
  online: true,
  active: true,
};

export const MOCK_ONLINE_PEERS: PeerInfo[] = [
  {
    id: "mock-peer-1",
    hostName: "teammate-pc",
    dnsName: "teammate-pc.tailnet.ts.net",
    tailscaleIp: "100.64.12.24",
    os: "windows",
    online: true,
    active: true,
  },
];
