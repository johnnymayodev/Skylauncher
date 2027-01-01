import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { PhoneApp } from "@/phone/phone-app";
import "@/index.css";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <PhoneApp />
  </StrictMode>,
);
