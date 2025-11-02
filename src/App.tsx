import { useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Layout } from "./components/Layout";
import { GraphCanvas } from "./components/GraphCanvas";
import { CommandPalette } from "./components/CommandPalette";
import { AIChat } from "./components/AIChat";
import { ActionBar } from "./components/ActionBar";
import { useStore } from "./store/useStore";
import "./App.css";

function App() {
  const { setDebugMode } = useStore();

  useEffect(() => {
    // Load debug mode preference on startup
    invoke('get_preferences').then((prefs: any) => {
      if (prefs.debug_mode !== undefined) {
        setDebugMode(prefs.debug_mode);
      }
    }).catch(console.error);
  }, [setDebugMode]);

  return (
    <Layout>
      <GraphCanvas />
      <CommandPalette />
      <AIChat />
      <ActionBar />
    </Layout>
  );
}

export default App;
