import React from "react";
import ReactDOM from "react-dom/client";
import { DesktopNotificationOverlay } from "./components/DesktopNotificationOverlay";
import "./index.css";

ReactDOM.createRoot(document.getElementById("notification-root")!).render(
  <React.StrictMode>
    <DesktopNotificationOverlay />
  </React.StrictMode>
);
