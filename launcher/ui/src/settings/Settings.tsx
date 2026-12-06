// The settings screen frame. PLACEHOLDER (Wave 1); the app-shell agent builds
// the frame and the general sections. Each feature agent fills its own folder:
// icons/ (feature A), themes/ (theme system), general/ (autolaunch, shell mode,
// per-app fullscreen). Back closes settings (core handles the key).

import { useFocusable } from "../core/focus";
import { IconsSection } from "./icons";
import { ThemesSection } from "./themes";
import { GeneralSection } from "./general";

export function Settings({ onClose }: { onClose: () => void }) {
  const close = useFocusable("settings-close", onClose, true);
  return (
    <main className="settings">
      <h1>Settings</h1>
      <GeneralSection />
      <IconsSection />
      <ThemesSection />
      <button type="button" ref={close.ref} {...close.props}>
        Back to home
      </button>
    </main>
  );
}
