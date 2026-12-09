import React from "react";
import ReactDOM from "react-dom/client";
import { TrayPopover } from "./components/TrayPopover";
import "./index.css";

ReactDOM.createRoot(document.getElementById("tray-root")!).render(
  <React.StrictMode>
    <TrayPopover />
  </React.StrictMode>
);
