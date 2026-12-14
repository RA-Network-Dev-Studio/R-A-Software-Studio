import React from "react";
import ReactDOM from "react-dom/client";
import { InstallerApp } from "./components/InstallerApp";
import { OptionsApp } from "./components/OptionsApp";
import "./index.css";

const isOptions = new URLSearchParams(window.location.search).get("mode") === "options";
ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>{isOptions ? <OptionsApp /> : <InstallerApp />}</React.StrictMode>
);
