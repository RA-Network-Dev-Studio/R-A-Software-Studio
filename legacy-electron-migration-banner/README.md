# Optional Alpha announcement

Only integrate after both named beta assets exist and are accessible to Alpha users. The target repository is private. Testers need repository access and a signed-in browser. No auto-update, filesystem access, background network request or forced redirect. The close button dismisses it for the current mount. The native dialog supports Escape and keyboard focus.

1. Copy this directory to `studio-ui/src/components/velocity`. Keep the PNG next to the CSS.
2. Import `{ VelocityBanner }` from `"./velocity/VelocityBanner"` in `App.tsx`. Mount `<VelocityBanner language={language} />` immediately before `<TopBar` inside the authenticated return.
3. Append to `studio-ui/electron/preload.ts` alongside the existing context bridge.

```ts
contextBridge.exposeInMainWorld("velocityDownload", (kind: string) =>
  ipcRenderer.invoke("velocity:download", kind));
```

4. In `studio-ui/electron/main.ts`, register beside the existing app:get-version handler. Retain the denial of window.open and the trusted sender check.

```ts
secureHandle("velocity:download", async (event, kind: unknown) => {
  if (event.sender !== mainWindow?.webContents ||
      (kind !== "Installer" && kind !== "Setup")) throw new Error("Invalid download");
  const base = "https://github.com/RA-Network-Dev-Studio/R-A-Software-Studio/releases/download/v1.0.0-beta/";
  await shell.openExternal(base + "RA-Studio-Velocity-1.0.0-beta-" + kind + ".exe");
});
```

5. Test both languages, dismiss, Escape, both filenames and a rejected invalid option in a local Alpha build. An external browser handles download after an explicit click. The banner never installs or runs a file.
