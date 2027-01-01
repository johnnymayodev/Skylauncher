import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { CompanionApp } from "@/companion/companion-app";
import "@/index.css";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <CompanionApp />
  </StrictMode>,
);
