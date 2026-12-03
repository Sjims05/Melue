import { keyRightClicks } from "@/lib/hotkeys";
import { createApp } from "vue";
import { getVersion } from "@tauri-apps/api/app";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "./style.css";
// Light or dark (follows the system unless set): the kit applies it when loaded.
import { devBuild, readDevBuild, startCopyMenu, startHoverTips, updatedFrom } from "@kael/kit";
import { isMobile } from "./platform";
import { startPlayback } from "./library/playback";
import { syncNowPlaying } from "./player/nowPlaying";
import { startSync } from "./library/sync";
import DesktopShell from "./shells/desktop/DesktopShell.vue";
import MobileShell from "./shells/mobile/MobileShell.vue";
import { startMelueTrail } from "./lib/report/trail";
import { setUpMelueReports } from "./lib/report/report";
import { showFirstStartOnce } from "./lib/firstStart";
import { appearance } from "./lib/appearance";
import { troubleshootingDetails } from "./settings/troubleshooting";
import { addDevPage, preloadPages, router, startPage } from "./router";

// Hover tips in the suite's style (every title).
startHoverTips();

// No browser right-click menu: Melue's own menus (e.g. a setting's "Reset to default") open where there is one; on an
// error, Copy and Copy with troubleshooting details (the kit's copy menu). Text fields keep the browser's. A right-click
// sent by a key (M, Shift+F10) is left alone: Melue's own menu opens just after.
startCopyMenu({ details: troubleshootingDetails, phone: () => isMobile, skip: (e) => keyRightClicks.has(e) });

async function start(shell = isMobile ? MobileShell : DesktopShell) {
  // Opening without a page asked for: the one Start on says (Display settings), there before the app mounts (mounting
  // takes the router to Home otherwise).
  // Melue Dev: its dev page (the kit's devBuild), there before the app is drawn.
  await readDevBuild(() => invoke("app_is_dev"));
  if (devBuild.value) {
    addDevPage();
    import("./dev/testHooks").then(({ installTestHooks }) => installTestHooks()).catch(() => {});
  }
  const page = startPage(appearance.startOn);
  if ((!location.hash || location.hash === "#/") && page !== "/") await router.replace(page).catch(() => {});
  // Phone and desktop have their own shell (navigation and layout) around the same pages.
  // The platform is fixed at build time, so the other shell is left out of the build.
  createApp(shell).use(router).mount("#app");
  preloadPages();
  // The app has drawn itself: the desktop window waits for this, hidden (no white window first), and so does
  // background work (startup.rs). A hidden window may not get animation frames, so a timer too.
  if (isTauri()) {
    let told = false;
    const ready = () => !told && (told = true) && invoke("window_ready", { pageMs: performance.now() }).catch(() => {});
    requestAnimationFrame(() => requestAnimationFrame(ready));
    setTimeout(ready, 100);
  }

  // The player's buttons, and counting what it plays (also what played while the app wasn't running).
  // Then what's playing is read again: the player may have resumed the last queue meanwhile.
  startPlayback()
    .catch((e) => console.error("melue: playback setup failed", e))
    .then(() => syncNowPlaying());
  // Links to Melue from outside it (melue://settings/<id>).
  if (isTauri()) import("./lib/links").then(({ followLinks }) => followLinks(router)).catch(() => {});
  // Updated since it last ran: New in Melue with what's new since, or a note with What's new at hand (the kit's updatedFrom).
  if (isTauri()) {
    getVersion().then(async (version) => {
      const from = updatedFrom("melue", version);
      if (from) (await import("./components/whatsNew/whatsNew")).afterUpdate(version, from);
    }).catch(() => {});
  }
  // Updating itself from the newest published release (lib/updates.ts).
  if (isTauri()) import("./lib/updates").then(({ followMelueUpdates }) => followMelueUpdates()).catch(() => {});
  // What a bug report says was done before it: the last steps and errors (the kit's trail, lib/report/trail.ts).
  startMelueTrail();
  // Report a bug (the kit's, with Melue's commands: lib/report/report.ts).
  setUpMelueReports();
  // Connect device: playing on another of your devices (player/remotePlayback.ts).
  if (isTauri()) import("./player/remotePlayback").then(({ startRemotePlayback }) => startRemotePlayback()).catch(() => {});
  // Whether a share is set up (sync buttons show only then), kept live.
  startSync().catch((e) => console.error("melue: sync status failed", e));
  // A device's first start: the guide (lib/firstStart.ts, which also tells the kit where "seen" is kept).
  if (isTauri()) showFirstStartOnce().catch(() => {});
}

/** The tray's player (desktop: src-tauri tray.rs): its own small page in its own window, following the player. */
async function startTray() {
  const { default: TrayPlayer } = await import("./shells/tray/TrayPlayer.vue");
  createApp(TrayPlayer).mount("#app");
  const { startNowPlaying } = await import("./player/nowPlaying");
  await startNowPlaying();
  await syncNowPlaying();
}

// In a dev browser (no Melue behind it), sample answers first: see dev/browserPreview.ts. Left out of the build.
if (isTauri() && !isMobile && getCurrentWindow().label === "tray") {
  startTray().catch((e) => console.error("melue: tray player", e));
} else if (import.meta.env.DEV && !isTauri()) {
  import("./dev/browserPreview").then(({ installBrowserPreview }) => {
    installBrowserPreview();
    // ?phone: the phone's frame, to look at it in the browser.
    start(new URLSearchParams(location.search).has("phone") ? MobileShell : undefined);
  });
} else {
  start();
}
