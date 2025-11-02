import { useState, useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { useStore } from '../store/useStore';
import { X, Download, Trash2, Key } from 'lucide-react';

interface ModelStatus {
  all_present: boolean;
  missing: string[];
  present: string[];
}

interface StorageUsage {
  total_bytes: number;
  total_gb: number;
}

export function Settings() {
  const { settingsOpen, setSettingsOpen, debugMode, setDebugMode } = useStore();
  const open = settingsOpen;
  const setOpen = setSettingsOpen;
  const { mode, setMode } = useStore();
  const [modelStatus, setModelStatus] = useState<ModelStatus | null>(null);
  const [storageUsage, setStorageUsage] = useState<StorageUsage | null>(null);
  const [apiKeyConfigured, setApiKeyConfigured] = useState(false);
  const [apiKeyInput, setApiKeyInput] = useState('');
  const [apiBaseUrl, setApiBaseUrl] = useState('https://api.openai.com/v1');
  const [modelName, setModelName] = useState('gpt-4');
  const [downloading, setDownloading] = useState<string | null>(null);

  useEffect(() => {
    if (open) {
      loadSettings();
      loadPreferences();
    }
  }, [open]);

  const loadPreferences = async () => {
    try {
      const prefs = await invoke('get_preferences') as { inference_mode: string; api_base_url?: string; model_name?: string; debug_mode?: boolean };
      setMode(prefs.inference_mode as 'offline' | 'online');
      if (prefs.api_base_url) {
        setApiBaseUrl(prefs.api_base_url);
      }
      if (prefs.model_name) {
        setModelName(prefs.model_name);
      }
      if (prefs.debug_mode !== undefined) {
        setDebugMode(prefs.debug_mode);
      }
    } catch (error) {
      console.error('Failed to load preferences:', error);
    }
  };

  const loadSettings = async () => {
    try {
      const status = await invoke('check_models');
      setModelStatus(status as ModelStatus);

      const usage = await invoke('get_storage_usage');
      setStorageUsage(usage as StorageUsage);

      const hasKey = await invoke('get_api_key_status', { service: 'openai' });
      setApiKeyConfigured(hasKey as boolean);
    } catch (error) {
      console.error('Failed to load settings:', error);
    }
  };

  const handleDownloadModel = async (modelName: string) => {
    setDownloading(modelName);
    try {
      await invoke('download_model', { modelName });
      await loadSettings();
    } catch (error) {
      console.error('Download failed:', error);
      alert(`Failed to download model: ${error}`);
    } finally {
      setDownloading(null);
    }
  };

  const handleSaveApiKey = async () => {
    try {
      await invoke('store_api_key', { service: 'openai', key: apiKeyInput });
      setApiKeyConfigured(true);
      setApiKeyInput('');
      alert('API key saved successfully');
    } catch (error) {
      console.error('Failed to save API key:', error);
      alert(`Failed to save API key: ${error}`);
    }
  };

  const handleSavePreferences = async () => {
    try {
      await invoke('save_preferences', { 
        mode: mode, 
        apiBaseUrl: apiBaseUrl || null,
        modelName: modelName || null,
        debugMode: debugMode
      });
      alert('Preferences saved');
    } catch (error) {
      console.error('Failed to save preferences:', error);
      alert(`Failed to save preferences: ${error}`);
    }
  };

  const handleToggleDebugMode = async () => {
    const newDebugMode = !debugMode;
    setDebugMode(newDebugMode);
    try {
      await invoke('save_preferences', { 
        mode: mode, 
        apiBaseUrl: apiBaseUrl || null,
        modelName: modelName || null,
        debugMode: newDebugMode
      });
    } catch (error) {
      console.error('Failed to save debug mode:', error);
    }
  };

  const handleDeleteApiKey = async () => {
    try {
      await invoke('delete_api_key', { service: 'openai' });
      setApiKeyConfigured(false);
      alert('API key deleted');
    } catch (error) {
      console.error('Failed to delete API key:', error);
      alert(`Failed to delete API key: ${error}`);
    }
  };

  if (!open) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50">
      <div className="w-full max-w-2xl max-h-[90vh] bg-gray-800 border border-gray-700 rounded-lg shadow-xl flex flex-col overflow-hidden">
        {/* Header */}
        <div className="flex items-center justify-between px-6 py-4 border-b border-gray-700">
          <h2 className="text-xl font-semibold">Settings</h2>
          <button
            onClick={() => setOpen(false)}
            className="p-1 hover:bg-gray-700 rounded transition-colors"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Content */}
        <div className="flex-1 overflow-y-auto p-6 space-y-6">
          {/* Inference Mode */}
          <div>
            <h3 className="text-lg font-medium mb-3">Inference Mode</h3>
            <div className="flex gap-3 mb-3">
              <button
                onClick={async () => {
                  setMode('offline');
                  await handleSavePreferences();
                }}
                className={`px-4 py-2 rounded transition-colors ${
                  mode === 'offline'
                    ? 'bg-blue-600 text-white'
                    : 'bg-gray-700 text-gray-300 hover:bg-gray-600'
                }`}
              >
                Offline
              </button>
              <button
                onClick={async () => {
                  setMode('online');
                  await handleSavePreferences();
                }}
                className={`px-4 py-2 rounded transition-colors ${
                  mode === 'online'
                    ? 'bg-blue-600 text-white'
                    : 'bg-gray-700 text-gray-300 hover:bg-gray-600'
                }`}
              >
                Online
              </button>
            </div>
          </div>

          {/* API Configuration */}
          {mode === 'online' && (
            <div>
              <h3 className="text-lg font-medium mb-3">API Configuration</h3>
              <div className="space-y-3">
                <div>
                  <label className="block text-sm text-gray-400 mb-1">Base URL</label>
                  <input
                    type="text"
                    value={apiBaseUrl}
                    onChange={(e) => setApiBaseUrl(e.target.value)}
                    onBlur={handleSavePreferences}
                    className="w-full px-3 py-2 bg-gray-700 text-white rounded border border-gray-600 focus:outline-none focus:border-blue-500"
                    placeholder="https://api.openai.com/v1"
                  />
                  <p className="text-xs text-gray-500 mt-1">
                    For OpenRouter, use: https://openrouter.ai/api/v1
                  </p>
                </div>
                <div>
                  <label className="block text-sm text-gray-400 mb-1">Model Name</label>
                  <input
                    type="text"
                    value={modelName}
                    onChange={(e) => setModelName(e.target.value)}
                    onBlur={handleSavePreferences}
                    className="w-full px-3 py-2 bg-gray-700 text-white rounded border border-gray-600 focus:outline-none focus:border-blue-500"
                    placeholder="gpt-4, gpt-3.5-turbo, openrouter/anthropic/claude-3-opus"
                  />
                  <p className="text-xs text-gray-500 mt-1">
                    For OpenRouter, use format: openrouter/model-name (e.g., openrouter/anthropic/claude-3-opus)
                  </p>
                </div>
                <div>
                  <label className="block text-sm text-gray-400 mb-1">API Key</label>
                  {apiKeyConfigured ? (
                    <div className="flex items-center gap-2">
                      <span className="text-sm text-green-400">✓ Configured</span>
                      <button
                        onClick={handleDeleteApiKey}
                        className="px-3 py-1 text-sm bg-red-600 hover:bg-red-700 rounded flex items-center gap-1"
                      >
                        <Trash2 className="w-4 h-4" />
                        Delete
                      </button>
                    </div>
                  ) : (
                    <div className="flex gap-2">
                      <input
                        type="password"
                        value={apiKeyInput}
                        onChange={(e) => setApiKeyInput(e.target.value)}
                        className="flex-1 px-3 py-2 bg-gray-700 text-white rounded border border-gray-600 focus:outline-none focus:border-blue-500"
                        placeholder="sk-..."
                      />
                      <button
                        onClick={handleSaveApiKey}
                        disabled={!apiKeyInput.trim()}
                        className="px-4 py-2 bg-blue-600 hover:bg-blue-700 rounded disabled:opacity-50 flex items-center gap-2"
                      >
                        <Key className="w-4 h-4" />
                        Save
                      </button>
                    </div>
                  )}
                </div>
              </div>
            </div>
          )}

          {/* Model Status */}
          <div>
            <h3 className="text-lg font-medium mb-3">Models</h3>
            {modelStatus ? (
              <div className="space-y-2">
                {modelStatus.missing.length > 0 && (
                  <div>
                    <p className="text-sm text-gray-400 mb-2">Missing Models:</p>
                    {modelStatus.missing.map((model) => (
                      <div key={model} className="flex items-center justify-between bg-gray-700 rounded p-2">
                        <span>{model}</span>
                        <button
                          onClick={() => handleDownloadModel(model)}
                          disabled={downloading === model}
                          className="px-3 py-1 text-sm bg-blue-600 hover:bg-blue-700 rounded disabled:opacity-50 flex items-center gap-1"
                        >
                          <Download className="w-4 h-4" />
                          {downloading === model ? 'Downloading...' : 'Download'}
                        </button>
                      </div>
                    ))}
                  </div>
                )}
                {modelStatus.present.length > 0 && (
                  <div>
                    <p className="text-sm text-gray-400 mb-2">Installed Models:</p>
                    {modelStatus.present.map((model) => (
                      <div key={model} className="bg-gray-700 rounded p-2 text-sm">
                        ✓ {model}
                      </div>
                    ))}
                  </div>
                )}
                {modelStatus.all_present && (
                  <p className="text-sm text-green-400">All required models are installed</p>
                )}
              </div>
            ) : (
              <p className="text-sm text-gray-400">Loading model status...</p>
            )}
          </div>

          {/* Debug Mode */}
          <div>
            <h3 className="text-lg font-medium mb-3">Debug</h3>
            <div className="flex items-center justify-between">
              <div>
                <p className="text-sm text-gray-300">Debug Mode</p>
                <p className="text-xs text-gray-400">Show chunk details in DetailPane</p>
              </div>
              <button
                onClick={handleToggleDebugMode}
                className={`relative w-12 h-6 rounded-full transition-colors ${
                  debugMode ? 'bg-blue-600' : 'bg-gray-700'
                }`}
              >
                <div
                  className={`absolute top-1 left-1 w-4 h-4 bg-white rounded-full transition-transform ${
                    debugMode ? 'translate-x-6' : 'translate-x-0'
                  }`}
                />
              </button>
            </div>
          </div>

          {/* Storage Usage */}
          {storageUsage && (
            <div>
              <h3 className="text-lg font-medium mb-3">Storage</h3>
              <div className="space-y-1 text-sm text-gray-400">
                <p>Total: {storageUsage.total_gb.toFixed(2)} GB</p>
                {(storageUsage as any).models_gb !== undefined && (
                  <p className="text-xs">Models: {((storageUsage as any).models_gb as number).toFixed(2)} GB</p>
                )}
                {(storageUsage as any).database_bytes !== undefined && (
                  <p className="text-xs">Database: {(((storageUsage as any).database_bytes as number) / 1_000_000).toFixed(2)} MB</p>
                )}
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

