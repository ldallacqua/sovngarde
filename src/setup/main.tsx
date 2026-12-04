// Entry of the setup window (crates/setup embeds the build of setup.html, made by vite.setup.config.ts).
import "@fontsource-variable/inter";
import "@fontsource-variable/cinzel";
import "@fontsource-variable/jetbrains-mono";
import "../styles.css";

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { useStore } from "@/lib/store";
import { init } from "./bridge";
import { SetupApp } from "./SetupApp";

// Only the language is used from the app's store: the shared components translate with it.
useStore.setState({ language: init.lang });
document.documentElement.lang = init.lang;

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <SetupApp />
  </StrictMode>,
);
