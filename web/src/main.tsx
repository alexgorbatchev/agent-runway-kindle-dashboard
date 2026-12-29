import { DensityProvider, ThemeProvider } from "@alexgorbatchev/shadcn";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { WifiSetupApp } from "./components/WifiSetupApp";
import "./styles.css";

const root = document.getElementById("root");
if (!root) {
  throw new Error("The page has no application root");
}

createRoot(root).render(
  <StrictMode>
    <ThemeProvider defaultTheme="system" storageKey="kindle-portal.theme">
      <DensityProvider density="comfortable" touchOnMobile>
        <WifiSetupApp />
      </DensityProvider>
    </ThemeProvider>
  </StrictMode>,
);
