import crypto from "crypto";
import fs from "fs/promises";

export function hashBuffer(buffer: Buffer): string {
  return crypto.createHash("sha256").update(buffer).digest("hex");
}

export async function hashFile(filePath: string): Promise<string> {
  const data = await fs.readFile(filePath);
  return hashBuffer(data);
}
