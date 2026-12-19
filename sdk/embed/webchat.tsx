import { createElement } from "react";
import { createRoot } from "react-dom/client";
import { FastgenticWebchat, type FastgenticWebchatProps } from "@fastgentic/react";
import "@fastgentic/react/presentation.css";
import "@fastgentic/react/webchat.css";

export function mountWebchat(element: HTMLElement, options: FastgenticWebchatProps) {
  const root = createRoot(element);
  const render = (props: FastgenticWebchatProps) => root.render(createElement(FastgenticWebchat, props));
  render(options);
  return { update: render, unmount: () => root.unmount() };
}
