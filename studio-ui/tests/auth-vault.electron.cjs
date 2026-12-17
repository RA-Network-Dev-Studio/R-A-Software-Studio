const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const { app } = require("electron");
const { AuthVaultService } = require("../dist-electron/authVault.js");

(async () => {
  const userData = await fs.mkdtemp(path.join(os.tmpdir(), "ra-electron-auth-"));
  try {
    await app.whenReady();
    app.setPath("userData", userData);
    const auth = new AuthVaultService();

    const empty = await auth.getStatus();
    assert.equal(empty.hasVault, false, "fresh profile must not have a vault");

    const registered = await auth.register("IntegrationUser", "Correct-Horse-2026!", false);
    assert.equal(registered.success, true, "registration should create an encrypted local profile");

    const status = await auth.getStatus();
    assert.equal(status.hasVault, true);
    assert.equal(status.savedUsername, "IntegrationUser");
    assert.equal(status.autoUnlocked, true);

    await auth.lockAndSignOut();
    const wrongPassword = await auth.login("Incorrect-Horse-2026!", false);
    assert.equal(wrongPassword.success, false);
    assert.equal(wrongPassword.error, "INVALID_PASSWORD");

    const login = await auth.login("Correct-Horse-2026!", false);
    assert.equal(login.success, true);
    assert.equal(login.identity.username, "IntegrationUser");

    const changed = await auth.changePassword("Correct-Horse-2026!", "New-Correct-2026!");
    assert.equal(changed.success, true);

    await auth.lockAndSignOut();
    const oldPassword = await auth.login("Correct-Horse-2026!", false);
    assert.equal(oldPassword.success, false);
    assert.equal(oldPassword.error, "INVALID_PASSWORD");

    const newPassword = await auth.login("New-Correct-2026!", false);
    assert.equal(newPassword.success, true);

    const oversizedPassword = await auth.login("x".repeat(2048), false);
    assert.equal(oversizedPassword.success, false);
    assert.equal(oversizedPassword.error, "INVALID_INPUT");

    const invalidImage = await auth.updateProfile({
      avatarDataUrl: "data:image/svg+xml;base64,PHN2Zy8+",
    });
    assert.equal(invalidImage.success, false);
    assert.equal(invalidImage.error, "INVALID_IMAGE");

    const profilePath = path.join(userData, "security", "profile.rastudio");
    const originalProfile = await fs.readFile(profilePath);
    const malformedKdf = JSON.parse(originalProfile.toString("utf8"));
    malformedKdf.kdf.N = 32768;
    malformedKdf.kdf.r = 16;
    malformedKdf.kdf.p = 4;
    await fs.writeFile(profilePath, JSON.stringify(malformedKdf), "utf8");
    await auth.lockAndSignOut();
    const rejectedKdf = await auth.login("New-Correct-2026!", false);
    assert.equal(rejectedKdf.success, false);
    assert.equal(rejectedKdf.error, "NO_VAULT");
    await fs.writeFile(profilePath, originalProfile);
    const restoredProfile = await auth.login("New-Correct-2026!", false);
    assert.equal(restoredProfile.success, true);

    const deleted = await auth.deleteProfile("New-Correct-2026!");
    assert.equal(deleted.success, true);
    assert.equal((await auth.getStatus()).hasVault, false);

    process.stdout.write("Electron AuthVault integration checks passed.\n");
    app.exit(0);
  } catch (error) {
    console.error(error);
    app.exit(1);
  } finally {
    await fs.rm(userData, { recursive: true, force: true }).catch(() => undefined);
  }
})();
