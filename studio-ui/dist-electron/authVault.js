"use strict";
var __importDefault = (this && this.__importDefault) || function (mod) {
    return (mod && mod.__esModule) ? mod : { "default": mod };
};
Object.defineProperty(exports, "__esModule", { value: true });
exports.AuthVaultService = void 0;
const crypto_1 = __importDefault(require("crypto"));
const electron_1 = require("electron");
const fs_1 = __importDefault(require("fs"));
const promises_1 = __importDefault(require("fs/promises"));
const path_1 = __importDefault(require("path"));
const VAULT_FORMAT_V2 = "RA-STUDIO-VAULT-V2";
const VAULT_FORMAT_V1 = "RA-STUDIO-VAULT-V1";
const KEY_LEN = 32;
const SCRYPT_N = 16384;
const SCRYPT_R = 8;
const SCRYPT_P = 1;
const SCRYPT_MAXMEM = 64 * 1024 * 1024;
function getVaultDir() {
    return path_1.default.join(electron_1.app.getPath("userData"), "security");
}
function getVaultPath() {
    return path_1.default.join(getVaultDir(), "profile.rastudio");
}
function getSessionTokenPath() {
    return path_1.default.join(getVaultDir(), "session.dpapi");
}
function deriveKeyScrypt(password, salt, N = SCRYPT_N, r = SCRYPT_R, p = SCRYPT_P) {
    return new Promise((resolve, reject) => {
        crypto_1.default.scrypt(password, salt, KEY_LEN, { N, r, p, maxmem: SCRYPT_MAXMEM }, (err, derived) => {
            if (err)
                reject(err);
            else
                resolve(derived);
        });
    });
}
function deriveKeyPbkdf2(password, salt, iterations) {
    return new Promise((resolve, reject) => {
        crypto_1.default.pbkdf2(password, salt, iterations, KEY_LEN, "sha512", (err, derived) => {
            if (err)
                reject(err);
            else
                resolve(derived);
        });
    });
}
function buildAad(format, username) {
    return Buffer.from(`${format}:${username}`, "utf-8");
}
function encryptPayload(key, payload) {
    const iv = crypto_1.default.randomBytes(12);
    const cipher = crypto_1.default.createCipheriv("aes-256-gcm", key, iv);
    cipher.setAAD(buildAad(VAULT_FORMAT_V2, payload.username));
    const plaintext = Buffer.from(JSON.stringify(payload), "utf-8");
    const encrypted = Buffer.concat([cipher.update(plaintext), cipher.final()]);
    const authTag = cipher.getAuthTag();
    return {
        ivHex: iv.toString("hex"),
        authTagHex: authTag.toString("hex"),
        ciphertextHex: encrypted.toString("hex"),
    };
}
function decryptPayload(key, vault) {
    const iv = Buffer.from(vault.ivHex, "hex");
    const authTag = Buffer.from(vault.authTagHex, "hex");
    const ciphertext = Buffer.from(vault.ciphertextHex, "hex");
    const decipher = crypto_1.default.createDecipheriv("aes-256-gcm", key, iv);
    if (vault.format === VAULT_FORMAT_V2) {
        decipher.setAAD(buildAad(VAULT_FORMAT_V2, vault.username));
    }
    decipher.setAuthTag(authTag);
    const decrypted = Buffer.concat([decipher.update(ciphertext), decipher.final()]);
    return JSON.parse(decrypted.toString("utf-8"));
}
async function readVaultFile() {
    const vp = getVaultPath();
    if (!fs_1.default.existsSync(vp))
        return null;
    try {
        const raw = await promises_1.default.readFile(vp, "utf-8");
        const parsed = JSON.parse(raw);
        const validFormat = parsed.format === VAULT_FORMAT_V2 || parsed.format === VAULT_FORMAT_V1;
        if (!validFormat || !parsed.ciphertextHex || !parsed.kdf?.saltHex)
            return null;
        return parsed;
    }
    catch {
        return null;
    }
}
async function persistSessionKey(key) {
    if (!electron_1.safeStorage.isEncryptionAvailable())
        return;
    await promises_1.default.mkdir(getVaultDir(), { recursive: true });
    const encrypted = electron_1.safeStorage.encryptString(key.toString("hex"));
    await promises_1.default.writeFile(getSessionTokenPath(), encrypted);
}
async function clearSessionKey() {
    const sp = getSessionTokenPath();
    if (fs_1.default.existsSync(sp)) {
        await promises_1.default.rm(sp, { force: true });
    }
}
async function tryLoadSessionKey() {
    const sp = getSessionTokenPath();
    if (!fs_1.default.existsSync(sp) || !electron_1.safeStorage.isEncryptionAvailable())
        return null;
    try {
        const blob = await promises_1.default.readFile(sp);
        const hex = electron_1.safeStorage.decryptString(blob);
        const key = Buffer.from(hex, "hex");
        return key.length === KEY_LEN ? key : null;
    }
    catch {
        return null;
    }
}
class AuthVaultService {
    activeIdentity = null;
    failedAttempts = 0;
    lockedUntilMs = 0;
    async getStatus() {
        const vault = await readVaultFile();
        const keepSignedInAvailable = electron_1.safeStorage.isEncryptionAvailable();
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
                return {
                    hasVault: true,
                    savedUsername: vault.username,
                    keepSignedInAvailable,
                    autoUnlocked: true,
                    identity,
                };
            }
            catch {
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
    async register(username, password, keepSignedIn) {
        const cleanUser = username.trim();
        if (cleanUser.length < 2) {
            return { success: false, error: "USERNAME_TOO_SHORT" };
        }
        if (password.length < 6) {
            return { success: false, error: "PASSWORD_TOO_SHORT" };
        }
        const salt = crypto_1.default.randomBytes(32);
        const key = await deriveKeyScrypt(password, salt);
        const identity = {
            username: cleanUser,
            identityKeyHex: crypto_1.default.randomBytes(32).toString("hex"),
            createdAt: Date.now(),
        };
        const encrypted = encryptPayload(key, identity);
        const vaultFile = {
            format: VAULT_FORMAT_V2,
            username: cleanUser,
            kdf: {
                algorithm: "scrypt",
                N: SCRYPT_N,
                r: SCRYPT_R,
                p: SCRYPT_P,
                saltHex: salt.toString("hex"),
            },
            cipher: "AES-256-GCM",
            ivHex: encrypted.ivHex,
            authTagHex: encrypted.authTagHex,
            ciphertextHex: encrypted.ciphertextHex,
            updatedAt: Date.now(),
        };
        await promises_1.default.mkdir(getVaultDir(), { recursive: true });
        await promises_1.default.writeFile(getVaultPath(), JSON.stringify(vaultFile, null, 2), "utf-8");
        if (keepSignedIn)
            await persistSessionKey(key);
        else
            await clearSessionKey();
        this.failedAttempts = 0;
        this.lockedUntilMs = 0;
        this.activeIdentity = identity;
        return { success: true, identity };
    }
    async login(password, keepSignedIn) {
        const now = Date.now();
        if (now < this.lockedUntilMs) {
            return {
                success: false,
                error: "RATE_LIMITED",
                retryAfterSec: Math.ceil((this.lockedUntilMs - now) / 1000),
            };
        }
        const vault = await readVaultFile();
        if (!vault) {
            return { success: false, error: "NO_VAULT" };
        }
        try {
            const salt = Buffer.from(vault.kdf.saltHex, "hex");
            const key = vault.kdf.algorithm === "scrypt"
                ? await deriveKeyScrypt(password, salt, vault.kdf.N, vault.kdf.r, vault.kdf.p)
                : await deriveKeyPbkdf2(password, salt, vault.kdf.iterations || 310000);
            const identity = decryptPayload(key, vault);
            this.failedAttempts = 0;
            this.lockedUntilMs = 0;
            if (keepSignedIn)
                await persistSessionKey(key);
            else
                await clearSessionKey();
            this.activeIdentity = identity;
            return { success: true, identity };
        }
        catch {
            this.failedAttempts += 1;
            // Progressive brute-force delay starting at attempt 2 (1s, 2s, 4s, 8s, 15s, max 30s)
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
    }
    async lockAndSignOut() {
        this.activeIdentity = null;
        await clearSessionKey();
    }
    async exportEncryptedProfile(destFilePath) {
        const vp = getVaultPath();
        if (!fs_1.default.existsSync(vp)) {
            return { success: false, error: "NO_VAULT" };
        }
        await promises_1.default.copyFile(vp, destFilePath);
        return { success: true };
    }
    async importEncryptedProfile(sourceFilePath) {
        try {
            const raw = await promises_1.default.readFile(sourceFilePath, "utf-8");
            const parsed = JSON.parse(raw);
            const validFormat = parsed.format === VAULT_FORMAT_V2 || parsed.format === VAULT_FORMAT_V1;
            if (!validFormat ||
                parsed.cipher !== "AES-256-GCM" ||
                !parsed.username ||
                !parsed.ivHex ||
                !parsed.authTagHex ||
                !parsed.ciphertextHex ||
                !parsed.kdf?.saltHex) {
                return { success: false, error: "INVALID_PROFILE_FILE" };
            }
            await promises_1.default.mkdir(getVaultDir(), { recursive: true });
            await promises_1.default.writeFile(getVaultPath(), JSON.stringify(parsed, null, 2), "utf-8");
            await clearSessionKey();
            this.activeIdentity = null;
            this.failedAttempts = 0;
            this.lockedUntilMs = 0;
            return { success: true, username: parsed.username };
        }
        catch {
            return { success: false, error: "INVALID_PROFILE_FILE" };
        }
    }
}
exports.AuthVaultService = AuthVaultService;
