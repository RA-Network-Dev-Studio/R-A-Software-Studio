import crypto from "crypto";
import { app, safeStorage } from "electron";
import fs from "fs";
import fsp from "fs/promises";
import path from "path";

const VAULT_FORMAT_V2 = "RA-STUDIO-VAULT-V2";
const VAULT_FORMAT_V1 = "RA-STUDIO-VAULT-V1";
const KEY_LEN = 32;
const SCRYPT_N = 16384;
const SCRYPT_R = 8;
const SCRYPT_P = 1;
const SCRYPT_MAXMEM = 64 * 1024 * 1024;

export interface EncryptedVaultFile {
  format: typeof VAULT_FORMAT_V2 | typeof VAULT_FORMAT_V1;
  username: string;
  kdf: {
    algorithm: "scrypt" | "PBKDF2";
    N?: number;
    r?: number;
    p?: number;
    digest?: "sha512";
    iterations?: number;
    saltHex: string;
  };
  cipher: "AES-256-GCM";
  ivHex: string;
  authTagHex: string;
  ciphertextHex: string;
  updatedAt: number;
}

export interface DecryptedIdentity {
  username: string;
  identityKeyHex: string;
  createdAt: number;
  avatarDataUrl?: string | null;
  bannerDataUrl?: string | null;
}

export interface AuthStatus {
  hasVault: boolean;
  savedUsername: string | null;
  keepSignedInAvailable: boolean;
  autoUnlocked: boolean;
  identity: DecryptedIdentity | null;
}

const MAX_VAULT_FILE_BYTES = 22 * 1024 * 1024;
const MAX_PROFILE_IMAGE_DATA_URL = 3_600_000;

async function readBoundedRegularFile(filePath: string, maxBytes: number): Promise<string> {
  const metadata = await fsp.lstat(filePath);
  if (!metadata.isFile() || metadata.isSymbolicLink() || metadata.size > maxBytes) {
    throw new Error("Invalid or oversized protected file.");
  }
  const contents = await fsp.readFile(filePath, "utf-8");
  if (Buffer.byteLength(contents, "utf-8") > maxBytes) {
    throw new Error("Protected file exceeds its size limit.");
  }
  return contents;
}

function validPasswordInput(password: unknown): password is string {
  return typeof password === "string" && password.length > 0 && password.length <= 1024;
}

function validProfileImage(value: unknown): value is string | null {
  return value === null || (typeof value === "string" &&
    value.length <= MAX_PROFILE_IMAGE_DATA_URL &&
    /^data:image\/(?:png|jpeg|webp);base64,[A-Za-z0-9+/]*={0,2}$/.test(value));
}

function getVaultDir(): string {
  return path.join(app.getPath("userData"), "security");
}

function getVaultPath(): string {
  return path.join(getVaultDir(), "profile.rastudio");
}

function getSessionTokenPath(): string {
  return path.join(getVaultDir(), "session.dpapi");
}

function deriveKeyScrypt(
  password: string,
  salt: Buffer,
  N = SCRYPT_N,
  r = SCRYPT_R,
  p = SCRYPT_P
): Promise<Buffer> {
  return new Promise((resolve, reject) => {
    crypto.scrypt(password, salt, KEY_LEN, { N, r, p, maxmem: SCRYPT_MAXMEM }, (err, derived) => {
      if (err) reject(err);
      else resolve(derived);
    });
  });
}

function deriveKeyPbkdf2(password: string, salt: Buffer, iterations: number): Promise<Buffer> {
  return new Promise((resolve, reject) => {
    crypto.pbkdf2(password, salt, iterations, KEY_LEN, "sha512", (err, derived) => {
      if (err) reject(err);
      else resolve(derived);
    });
  });
}

function buildAad(format: string, username: string): Buffer {
  return Buffer.from(`${format}:${username}`, "utf-8");
}

function encryptPayload(
  key: Buffer,
  payload: DecryptedIdentity
): { ivHex: string; authTagHex: string; ciphertextHex: string } {
  const iv = crypto.randomBytes(12);
  const cipher = crypto.createCipheriv("aes-256-gcm", key, iv);
  cipher.setAAD(buildAad(VAULT_FORMAT_V2, payload.username));

  const plaintext = Buffer.from(JSON.stringify(payload), "utf-8");
  try {
    const encrypted = Buffer.concat([cipher.update(plaintext), cipher.final()]);
    const authTag = cipher.getAuthTag();
    return {
      ivHex: iv.toString("hex"),
      authTagHex: authTag.toString("hex"),
      ciphertextHex: encrypted.toString("hex"),
    };
  } finally {
    plaintext.fill(0);
  }
}

function decryptPayload(key: Buffer, vault: EncryptedVaultFile): DecryptedIdentity {
  const iv = Buffer.from(vault.ivHex, "hex");
  const authTag = Buffer.from(vault.authTagHex, "hex");
  const ciphertext = Buffer.from(vault.ciphertextHex, "hex");

  const decipher = crypto.createDecipheriv("aes-256-gcm", key, iv);
  if (vault.format === VAULT_FORMAT_V2) {
    decipher.setAAD(buildAad(VAULT_FORMAT_V2, vault.username));
  }
  decipher.setAuthTag(authTag);

  const decrypted = Buffer.concat([decipher.update(ciphertext), decipher.final()]);
  try {
    return JSON.parse(decrypted.toString("utf-8")) as DecryptedIdentity;
  } finally {
    decrypted.fill(0);
  }
}

function isValidEncryptedVault(value: unknown): value is EncryptedVaultFile {
  if (!value || typeof value !== "object") return false;
  const vault = value as Partial<EncryptedVaultFile>;
  if (
    (vault.format !== VAULT_FORMAT_V2 && vault.format !== VAULT_FORMAT_V1) ||
    vault.cipher !== "AES-256-GCM" ||
    typeof vault.username !== "string" ||
    vault.username.length < 2 ||
    vault.username.length > 32 ||
    typeof vault.ivHex !== "string" ||
    !/^[a-f0-9]{24}$/i.test(vault.ivHex) ||
    typeof vault.authTagHex !== "string" ||
    !/^[a-f0-9]{32}$/i.test(vault.authTagHex) ||
    typeof vault.ciphertextHex !== "string" ||
    vault.ciphertextHex.length > 20 * 1024 * 1024 ||
    vault.ciphertextHex.length % 2 !== 0 ||
    !/^[a-f0-9]*$/i.test(vault.ciphertextHex) ||
    !vault.kdf ||
    typeof vault.kdf.saltHex !== "string" ||
    !/^[a-f0-9]{64}$/i.test(vault.kdf.saltHex)
  ) {
    return false;
  }

  if (vault.kdf.algorithm === "scrypt") {
    const n = vault.kdf.N;
    const r = vault.kdf.r;
    const p = vault.kdf.p;
    if (
      !Number.isInteger(n) || n! < 16384 || n! > 32768 || (n! & (n! - 1)) !== 0 ||
      !Number.isInteger(r) || r! < 1 || r! > 16 ||
      !Number.isInteger(p) || p! < 1 || p! > 4 ||
      128 * r! * (n! + p! + 2) > SCRYPT_MAXMEM
    ) return false;
  } else if (vault.kdf.algorithm === "PBKDF2") {
    const iterations = vault.kdf.iterations;
    if (!Number.isInteger(iterations) || iterations! < 100000 || iterations! > 1000000) return false;
  } else {
    return false;
  }

  return true;
}

async function readVaultFile(): Promise<EncryptedVaultFile | null> {
  const vp = getVaultPath();
  if (!fs.existsSync(vp)) return null;
  try {
    const raw = await readBoundedRegularFile(vp, MAX_VAULT_FILE_BYTES);
    const parsed: unknown = JSON.parse(raw);
    return isValidEncryptedVault(parsed) ? parsed : null;
  } catch {
    return null;
  }
}

async function persistSessionKey(key: Buffer): Promise<void> {
  if (!safeStorage.isEncryptionAvailable()) return;
  await fsp.mkdir(getVaultDir(), { recursive: true, mode: 0o700 });
  const encrypted = safeStorage.encryptString(key.toString("hex"));
  const tempPath = `${getSessionTokenPath()}.${crypto.randomBytes(8).toString("hex")}.tmp`;
  await fsp.writeFile(tempPath, encrypted, { mode: 0o600, flag: "wx" });
  await fsp.rename(tempPath, getSessionTokenPath());
}

async function clearSessionKey(): Promise<void> {
  const sp = getSessionTokenPath();
  if (fs.existsSync(sp)) {
    await fsp.rm(sp, { force: true });
  }
}

async function tryLoadSessionKey(): Promise<Buffer | null> {
  const sp = getSessionTokenPath();
  if (!fs.existsSync(sp) || !safeStorage.isEncryptionAvailable()) return null;
  try {
    const metadata = await fsp.lstat(sp);
    if (!metadata.isFile() || metadata.isSymbolicLink() || metadata.size > 65536) return null;
    const blob = await fsp.readFile(sp);
    const hex = safeStorage.decryptString(blob);
    const key = Buffer.from(hex, "hex");
    if (key.length === KEY_LEN) return key;
    key.fill(0);
    return null;
  } catch {
    return null;
  }
}

export class AuthVaultService {
  private activeIdentity: DecryptedIdentity | null = null;
  private activeKey: Buffer | null = null;
  private failedAttempts = 0;
  private lockedUntilMs = 0;

  private async verifyPasswordAgainstVault(
    password: string,
    vault: EncryptedVaultFile
  ): Promise<{ key: Buffer; identity: DecryptedIdentity } | null> {
    let derivedKey: Buffer | null = null;
    try {
      if (!validPasswordInput(password)) return null;
      const salt = Buffer.from(vault.kdf.saltHex, "hex");
      derivedKey = vault.kdf.algorithm === "scrypt"
        ? await deriveKeyScrypt(password, salt, vault.kdf.N, vault.kdf.r, vault.kdf.p)
        : await deriveKeyPbkdf2(password, salt, vault.kdf.iterations || 310000);

      const identity = decryptPayload(derivedKey, vault);
      return { key: derivedKey, identity };
    } catch {
      derivedKey?.fill(0);
      return null;
    }
  }

  private async writeVaultV2(key: Buffer, saltHex: string, identity: DecryptedIdentity): Promise<void> {
    const encrypted = encryptPayload(key, identity);
    const vaultFile: EncryptedVaultFile = {
      format: VAULT_FORMAT_V2,
      username: identity.username,
      kdf: {
        algorithm: "scrypt",
        N: SCRYPT_N,
        r: SCRYPT_R,
        p: SCRYPT_P,
        saltHex,
      },
      cipher: "AES-256-GCM",
      ivHex: encrypted.ivHex,
      authTagHex: encrypted.authTagHex,
      ciphertextHex: encrypted.ciphertextHex,
      updatedAt: Date.now(),
    };
    await fsp.mkdir(getVaultDir(), { recursive: true, mode: 0o700 });
    const tempPath = `${getVaultPath()}.${crypto.randomBytes(8).toString("hex")}.tmp`;
    await fsp.writeFile(tempPath, JSON.stringify(vaultFile, null, 2), { encoding: "utf-8", mode: 0o600, flag: "wx" });
    await fsp.rename(tempPath, getVaultPath());
  }

  public async getStatus(): Promise<AuthStatus> {
    const vault = await readVaultFile();
    const keepSignedInAvailable = safeStorage.isEncryptionAvailable();

    if (!vault) {
      return {
        hasVault: false,
        savedUsername: null,
        keepSignedInAvailable,
        autoUnlocked: false,
        identity: null,
      };
    }

    if (this.activeIdentity) {
      return {
        hasVault: true,
        savedUsername: vault.username,
        keepSignedInAvailable,
        autoUnlocked: true,
        identity: this.activeIdentity,
      };
    }

    const savedKey = await tryLoadSessionKey();
    if (savedKey) {
      try {
        const identity = decryptPayload(savedKey, vault);
        this.activeIdentity = identity;
        this.activeKey = savedKey;
        return {
          hasVault: true,
          savedUsername: vault.username,
          keepSignedInAvailable,
          autoUnlocked: true,
          identity,
        };
      } catch {
        savedKey.fill(0);
        await clearSessionKey();
      }
    }

    return {
      hasVault: true,
      savedUsername: vault.username,
      keepSignedInAvailable,
      autoUnlocked: false,
      identity: null,
    };
  }

  public async register(
    username: string,
    password: string,
    keepSignedIn: boolean
  ): Promise<{ success: boolean; identity?: DecryptedIdentity; error?: string }> {
    if (typeof username !== "string" || !validPasswordInput(password) ||
        typeof keepSignedIn !== "boolean") {
      return { success: false, error: "INVALID_INPUT" };
    }
    const cleanUser = username.trim();
    if (cleanUser.length < 2 || cleanUser.length > 32 || !/^[\p{L}\p{N}_. -]+$/u.test(cleanUser)) {
      return { success: false, error: "INVALID_USERNAME" };
    }
    if (password.length < 12 || password.length > 1024) return { success: false, error: "PASSWORD_TOO_SHORT" };

    const salt = crypto.randomBytes(32);
    const key = await deriveKeyScrypt(password, salt);

    const identity: DecryptedIdentity = {
      username: cleanUser,
      identityKeyHex: crypto.randomBytes(32).toString("hex"),
      createdAt: Date.now(),
      avatarDataUrl: null,
      bannerDataUrl: null,
    };

    await this.writeVaultV2(key, salt.toString("hex"), identity);

    if (keepSignedIn) await persistSessionKey(key);
    else await clearSessionKey();

    this.failedAttempts = 0;
    this.lockedUntilMs = 0;
    this.activeIdentity = identity;
    this.activeKey?.fill(0);
    this.activeKey = key;
    return { success: true, identity };
  }

  public async login(
    password: string,
    keepSignedIn: boolean
  ): Promise<{ success: boolean; identity?: DecryptedIdentity; error?: string; retryAfterSec?: number }> {
    if (!validPasswordInput(password) || typeof keepSignedIn !== "boolean") {
      return { success: false, error: "INVALID_INPUT" };
    }
    const now = Date.now();
    if (now < this.lockedUntilMs) {
      return {
        success: false,
        error: "RATE_LIMITED",
        retryAfterSec: Math.ceil((this.lockedUntilMs - now) / 1000),
      };
    }

    const vault = await readVaultFile();
    if (!vault) return { success: false, error: "NO_VAULT" };

    const verified = await this.verifyPasswordAgainstVault(password, vault);
    if (verified) {
      this.failedAttempts = 0;
      this.lockedUntilMs = 0;
      if (keepSignedIn) await persistSessionKey(verified.key);
      else await clearSessionKey();

      this.activeIdentity = verified.identity;
      this.activeKey?.fill(0);
      this.activeKey = verified.key;
      return { success: true, identity: verified.identity };
    }

    this.failedAttempts += 1;
    if (this.failedAttempts >= 2) {
      const delayMs = Math.min(30000, Math.pow(2, this.failedAttempts - 2) * 1000);
      this.lockedUntilMs = Date.now() + delayMs;
      return {
        success: false,
        error: "RATE_LIMITED",
        retryAfterSec: Math.ceil(delayMs / 1000),
      };
    }
    return { success: false, error: "INVALID_PASSWORD" };
  }

  public async updateProfile(updates: {
    username?: string;
    avatarDataUrl?: string | null;
    bannerDataUrl?: string | null;
  }): Promise<{ success: boolean; identity?: DecryptedIdentity; error?: string }> {
    if (!updates || typeof updates !== "object" || !this.activeIdentity || !this.activeKey) {
      return { success: false, error: "SESSION_LOCKED" };
    }
    if (updates.username !== undefined) {
      if (typeof updates.username !== "string") return { success: false, error: "INVALID_USERNAME" };
      const candidate = updates.username.trim();
      if (candidate.length < 2 || candidate.length > 32 || !/^[\p{L}\p{N}_. -]+$/u.test(candidate)) {
        return { success: false, error: "INVALID_USERNAME" };
      }
    }
    if ((updates.avatarDataUrl !== undefined && !validProfileImage(updates.avatarDataUrl)) ||
        (updates.bannerDataUrl !== undefined && !validProfileImage(updates.bannerDataUrl))) {
      return { success: false, error: "INVALID_IMAGE" };
    }
    const vault = await readVaultFile();
    if (!vault) return { success: false, error: "NO_VAULT" };

    const nextUsername =
      typeof updates.username === "string" ? updates.username.trim() : this.activeIdentity.username;
    if (nextUsername.length < 2) {
      return { success: false, error: "USERNAME_TOO_SHORT" };
    }

    const nextIdentity: DecryptedIdentity = {
      ...this.activeIdentity,
      username: nextUsername,
      avatarDataUrl:
        updates.avatarDataUrl !== undefined ? updates.avatarDataUrl : this.activeIdentity.avatarDataUrl,
      bannerDataUrl:
        updates.bannerDataUrl !== undefined ? updates.bannerDataUrl : this.activeIdentity.bannerDataUrl,
    };

    // Preserve existing KDF salt when re-encrypting with active key
    const encrypted = encryptPayload(this.activeKey, nextIdentity);
    const updatedVault: EncryptedVaultFile = {
      ...vault,
      format: VAULT_FORMAT_V2,
      username: nextIdentity.username,
      ivHex: encrypted.ivHex,
      authTagHex: encrypted.authTagHex,
      ciphertextHex: encrypted.ciphertextHex,
      updatedAt: Date.now(),
    };

    const vaultPath = getVaultPath();
    const tempPath = `${vaultPath}.${crypto.randomBytes(8).toString("hex")}.tmp`;
    await fsp.writeFile(tempPath, JSON.stringify(updatedVault, null, 2), {
      encoding: "utf-8", mode: 0o600, flag: "wx",
    });
    await fsp.rename(tempPath, vaultPath);
    this.activeIdentity = nextIdentity;
    return { success: true, identity: nextIdentity };
  }

  public async changePassword(
    currentPassword: string,
    newPassword: string
  ): Promise<{ success: boolean; error?: string }> {
    if (!validPasswordInput(currentPassword) || typeof newPassword !== "string" ||
        newPassword.length < 12 || newPassword.length > 1024) {
      return { success: false, error: "PASSWORD_TOO_SHORT" };
    }
    const vault = await readVaultFile();
    if (!vault) return { success: false, error: "NO_VAULT" };

    const verified = await this.verifyPasswordAgainstVault(currentPassword, vault);
    if (!verified) return { success: false, error: "INVALID_PASSWORD" };

    const newSalt = crypto.randomBytes(32);
    const newKey = await deriveKeyScrypt(newPassword, newSalt);
    await this.writeVaultV2(newKey, newSalt.toString("hex"), verified.identity);
    verified.key.fill(0);
    this.activeKey?.fill(0);

    if (fs.existsSync(getSessionTokenPath())) {
      await persistSessionKey(newKey);
    }

    this.activeKey = newKey;
    this.activeIdentity = verified.identity;
    return { success: true };
  }

  public async deleteProfile(currentPassword: string): Promise<{ success: boolean; error?: string }> {
    const vault = await readVaultFile();
    if (!vault) return { success: false, error: "NO_VAULT" };

    const verified = await this.verifyPasswordAgainstVault(currentPassword, vault);
    if (!verified) return { success: false, error: "INVALID_PASSWORD" };
    verified.key.fill(0);

    await clearSessionKey();
    const vp = getVaultPath();
    if (fs.existsSync(vp)) {
      await fsp.rm(vp, { force: true });
    }

    this.activeIdentity = null;
    this.activeKey?.fill(0);
    this.activeKey = null;
    this.failedAttempts = 0;
    this.lockedUntilMs = 0;
    return { success: true };
  }

  public async lockAndSignOut(): Promise<void> {
    this.activeIdentity = null;
    this.activeKey?.fill(0);
    this.activeKey = null;
    await clearSessionKey();
  }

  public async exportEncryptedProfile(destFilePath: string): Promise<{ success: boolean; error?: string }> {
    const vp = getVaultPath();
    if (!fs.existsSync(vp)) return { success: false, error: "NO_VAULT" };
    await fsp.copyFile(vp, destFilePath);
    return { success: true };
  }

  public async importEncryptedProfile(
    sourceFilePath: string,
    password: string
  ): Promise<{ success: boolean; username?: string; backupPath?: string; error?: string }> {
    try {
      const raw = await readBoundedRegularFile(sourceFilePath, MAX_VAULT_FILE_BYTES);
      const parsed: unknown = JSON.parse(raw);
      if (!isValidEncryptedVault(parsed)) {
        return { success: false, error: "INVALID_PROFILE_FILE" };
      }

      // Authenticate the imported ciphertext before creating backups or touching the active vault.
      const verifiedImport = await this.verifyPasswordAgainstVault(password, parsed);
      if (!verifiedImport || verifiedImport.identity.username !== parsed.username ||
          typeof verifiedImport.identity.identityKeyHex !== "string" ||
          !/^[a-f0-9]{64}$/i.test(verifiedImport.identity.identityKeyHex) ||
          !Number.isFinite(verifiedImport.identity.createdAt)) {
        verifiedImport?.key.fill(0);
        return { success: false, error: "PROFILE_DECRYPTION_FAILED" };
      }
      verifiedImport.key.fill(0);

      await fsp.mkdir(getVaultDir(), { recursive: true, mode: 0o700 });

      // Stage and parse the imported file before touching the active profile.
      const vaultPath = getVaultPath();
      const stagedPath = `${vaultPath}.${crypto.randomBytes(8).toString("hex")}.import.tmp`;
      const stagedContent = JSON.stringify(parsed, null, 2);
      await fsp.writeFile(stagedPath, stagedContent, { encoding: "utf-8", mode: 0o600, flag: "wx" });
      const stagedParsed: unknown = JSON.parse(await fsp.readFile(stagedPath, "utf-8"));
      if (!isValidEncryptedVault(stagedParsed) || stagedParsed.username !== parsed.username) {
        await fsp.rm(stagedPath, { force: true });
        return { success: false, error: "INVALID_PROFILE_FILE" };
      }

      // Keep a recoverable copy of the current profile, then atomically swap.
      let backupPath: string | undefined;
      let movedOriginal = false;
      try {
        if (fs.existsSync(vaultPath)) {
          await readBoundedRegularFile(vaultPath, MAX_VAULT_FILE_BYTES);
          backupPath = `${vaultPath}.backup-${new Date().toISOString().replace(/[:.]/g, "-")}`;
          await fsp.copyFile(vaultPath, backupPath, fs.constants.COPYFILE_EXCL);
          await fsp.rename(vaultPath, `${vaultPath}.pre-import.tmp`);
          movedOriginal = true;
        }

        const previousPath = `${vaultPath}.pre-import.tmp`;
        await fsp.rename(stagedPath, vaultPath);
        if (movedOriginal) await fsp.rm(previousPath, { force: true });
      } catch (swapError) {
        await fsp.rm(stagedPath, { force: true }).catch(() => undefined);
        const previousPath = `${vaultPath}.pre-import.tmp`;
        if (movedOriginal && fs.existsSync(previousPath) && !fs.existsSync(vaultPath)) {
          await fsp.rename(previousPath, vaultPath).catch(() => undefined);
        }
        if (backupPath && !fs.existsSync(vaultPath) && fs.existsSync(backupPath)) {
          await fsp.copyFile(backupPath, vaultPath).catch(() => undefined);
        }
        throw swapError;
      }

      await clearSessionKey();
      this.activeIdentity = null;
      this.activeKey?.fill(0);
      this.activeKey = null;
      this.failedAttempts = 0;
      this.lockedUntilMs = 0;

      return { success: true, username: parsed.username, backupPath };
    } catch {
      return { success: false, error: "INVALID_PROFILE_FILE" };
    }
  }
}
