// File system navigation hooks for panel-aware browsing
// Provides navigate, goUp, goBack, goForward with browser-style history

import { useCallback } from "react";
import { useAppStore } from "@/lib/store";
import { getParentPath } from "@/lib/utils";

interface NavigationHistory {
  stack: string[];
  index: number;
}

const historyMap: Record<string, NavigationHistory> = {
  left: { stack: ["C:\\"], index: 0 },
  right: { stack: ["C:\\"], index: 0 },
};

function getHistory(panelId: "left" | "right"): NavigationHistory {
  return historyMap[panelId];
}

export function useNavigate(panelId: "left" | "right") {
  const setLeftPanelPath = useAppStore((s) => s.setLeftPanelPath);
  const setRightPanelPath = useAppStore((s) => s.setRightPanelPath);
  const clearSelection = useAppStore((s) => s.clearSelection);
  const setPath = panelId === "left" ? setLeftPanelPath : setRightPanelPath;

  return useCallback(
    (newPath: string) => {
      const history = getHistory(panelId);
      // Truncate forward history
      history.stack = history.stack.slice(0, history.index + 1);
      history.stack.push(newPath);
      history.index = history.stack.length - 1;
      setPath(newPath);
      clearSelection();
    },
    [panelId, setPath, clearSelection]
  );
}

export function useGoUp(panelId: "left" | "right") {
  const leftPanelPath = useAppStore((s) => s.leftPanelPath);
  const rightPanelPath = useAppStore((s) => s.rightPanelPath);
  const navigate = useNavigate(panelId);
  const currentPath = panelId === "left" ? leftPanelPath : rightPanelPath;

  return useCallback(() => {
    const parent = getParentPath(currentPath);
    if (parent !== currentPath) {
      navigate(parent);
    }
  }, [currentPath, navigate]);
}

export function useGoBack(panelId: "left" | "right") {
  const setLeftPanelPath = useAppStore((s) => s.setLeftPanelPath);
  const setRightPanelPath = useAppStore((s) => s.setRightPanelPath);
  const clearSelection = useAppStore((s) => s.clearSelection);
  const setPath = panelId === "left" ? setLeftPanelPath : setRightPanelPath;

  return useCallback(() => {
    const history = getHistory(panelId);
    if (history.index > 0) {
      history.index--;
      setPath(history.stack[history.index]);
      clearSelection();
    }
  }, [panelId, setPath, clearSelection]);
}

export function useGoForward(panelId: "left" | "right") {
  const setLeftPanelPath = useAppStore((s) => s.setLeftPanelPath);
  const setRightPanelPath = useAppStore((s) => s.setRightPanelPath);
  const clearSelection = useAppStore((s) => s.clearSelection);
  const setPath = panelId === "left" ? setLeftPanelPath : setRightPanelPath;

  return useCallback(() => {
    const history = getHistory(panelId);
    if (history.index < history.stack.length - 1) {
      history.index++;
      setPath(history.stack[history.index]);
      clearSelection();
    }
  }, [panelId, setPath, clearSelection]);
}

export function canGoBack(panelId: "left" | "right"): boolean {
  return getHistory(panelId).index > 0;
}

export function canGoForward(panelId: "left" | "right"): boolean {
  const history = getHistory(panelId);
  return history.index < history.stack.length - 1;
}
