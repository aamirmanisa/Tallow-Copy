import "./styles.css";
import { createApp } from "./ui/App";

const app = document.querySelector<HTMLElement>("#app");

if (!app) {
  throw new Error("Missing #app root element");
}

app.replaceChildren(createApp());
