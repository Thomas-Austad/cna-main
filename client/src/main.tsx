import React from "react";
import { createRoot } from "react-dom/client";
import { GameShell } from "./GameShell";
import "./style.css";

const root = document.getElementById("root");
if (!root) throw new Error("Missing application root element");

createRoot(root).render(
  <React.StrictMode>
    <GameShell />
  </React.StrictMode>,
);
