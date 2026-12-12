import { SnapshotService } from "./services/snapshotService";
import { SyncEngine } from "./services/syncEngine";
import { TailscaleDiscovery } from "./services/tailscaleDiscovery";
import { WsHub } from "./services/wsHub";
import { DEFAULT_ENGINE_PORT, ENGINE_VERSION } from "./types/protocol";
import { logger } from "./utils/logger";

async function bootstrap(): Promise<void> {
  const port = Number(process.env.ENGINE_PORT || DEFAULT_ENGINE_PORT);
  const discovery = new TailscaleDiscovery();
  const syncEngine = new SyncEngine();
  const snapshotService = new SnapshotService();
  const hub = new WsHub(discovery, syncEngine, snapshotService, port);

  logger.info("Bootstrap", `Starting Tailscale Studio Engine (${ENGINE_VERSION}) on port ${port}...`);

  await hub.start();
  process.stdout.write("RA_STUDIO_ENGINE_READY\n");

  let shuttingDown = false;
  const shutdown = async (signal: string): Promise<void> => {
    if (shuttingDown) return;
    shuttingDown = true;
    logger.info("Bootstrap", `Received ${signal}. Shutting down engine cleanly...`);
    await syncEngine.stopWatching();
    await hub.stop();
    process.exit(0);
  };

  process.on("SIGINT", () => void shutdown("SIGINT"));
  process.on("SIGTERM", () => void shutdown("SIGTERM"));
}

bootstrap().catch((err) => {
  logger.error("Bootstrap", "Fatal engine startup error", err);
  process.exit(1);
});
