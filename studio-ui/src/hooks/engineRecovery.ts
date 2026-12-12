const RECONNECT_DELAYS = [150, 350, 750, 1500] as const;

export class EngineRecovery {
  private retries = 0;
  private watchedFolder: string | null = null;
  private preferredPollInterval: number | null = null;

  nextFastRetry(): number | undefined {
    if (this.retries >= RECONNECT_DELAYS.length) return undefined;
    return RECONNECT_DELAYS[this.retries++];
  }

  setPollInterval(intervalMs: number): void {
    this.preferredPollInterval = intervalMs;
  }

  confirmWatch(folder: string | null): void {
    this.watchedFolder = folder;
  }

  onHello(activeFolder: string | null, reportedInterval?: number) {
    this.retries = 0;
    if (activeFolder) this.confirmWatch(activeFolder);

    return {
      restoreFolder: activeFolder ? null : this.watchedFolder,
      pollInterval: this.preferredPollInterval ?? reportedInterval,
      syncPollInterval: this.preferredPollInterval !== null && this.preferredPollInterval !== reportedInterval,
    };
  }
}
