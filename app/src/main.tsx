import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./ui/global.css";
import { AppFrame } from "./shell/AppFrame";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <AppFrame />
  </StrictMode>,
);
