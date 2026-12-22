import React from "react";
import ReactDOM from "react-dom/client";
import "@fontsource-variable/archivo/standard.css";
import "./styles.css";
import MediaRename from "./MediaRename";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <MediaRename />
  </React.StrictMode>,
);
