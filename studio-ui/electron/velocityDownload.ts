const release = "https://github.com/RA-Network-Dev-Studio/R-A-Software-Studio/releases/download/v1.0.0-beta.1/";

export function velocityDownloadUrl(kind: unknown): string {
  if (kind !== "Installer" && kind !== "Setup") throw new Error("Invalid installer choice");
  return release + "RA-Studio-Velocity-1.0.0-beta.1-" + kind + ".exe";
}
