type LogLevel = "INFO" | "WARN" | "ERROR" | "DEBUG";

function formatMessage(level: LogLevel, scope: string, message: string): string {
  const ts = new Date().toISOString();
  return `[${ts}] [${level}] [${scope}] ${message}`;
}

export const logger = {
  info(scope: string, message: string, meta?: unknown): void {
    if (meta !== undefined) {
      console.log(formatMessage("INFO", scope, message), meta);
    } else {
      console.log(formatMessage("INFO", scope, message));
    }
  },
  warn(scope: string, message: string, meta?: unknown): void {
    if (meta !== undefined) {
      console.warn(formatMessage("WARN", scope, message), meta);
    } else {
      console.warn(formatMessage("WARN", scope, message));
    }
  },
  error(scope: string, message: string, meta?: unknown): void {
    if (meta !== undefined) {
      console.error(formatMessage("ERROR", scope, message), meta);
    } else {
      console.error(formatMessage("ERROR", scope, message));
    }
  },
  debug(scope: string, message: string, meta?: unknown): void {
    if (process.env.ENGINE_DEBUG === "1") {
      if (meta !== undefined) {
        console.debug(formatMessage("DEBUG", scope, message), meta);
      } else {
        console.debug(formatMessage("DEBUG", scope, message));
      }
    }
  },
};
