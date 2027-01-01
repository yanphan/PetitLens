import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import Overlay from "./features/overlay/Overlay";
import { windowLabel } from "./services/ipc";
import "./themes/theme.css";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {windowLabel() === "overlay" ? <Overlay /> : <App />}
  </React.StrictMode>,
);
