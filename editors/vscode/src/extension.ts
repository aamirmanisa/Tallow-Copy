import * as path from "path";
import { workspace, ExtensionContext } from "vscode";
import {
  LanguageClient,
  LanguageClientOptions,
  ServerOptions,
  TransportKind,
} from "vscode-languageclient/node";

let client: LanguageClient;

export function activate(context: ExtensionContext) {
  const config = workspace.getConfiguration("nixe");
  const serverCommand = config.get<string>("serverPath") || "nixe";

  const serverOptions: ServerOptions = {
    command: serverCommand,
    args: ["lsp"],
    transport: TransportKind.stdio,
  };

  const clientOptions: LanguageClientOptions = {
    documentSelector: [{ scheme: "file", language: "nixe" }],
    synchronize: {
      fileEvents: workspace.createFileSystemWatcher("**/*.nx"),
    },
  };

  client = new LanguageClient(
    "nixe-lsp",
    "Nixe Language Server",
    serverOptions,
    clientOptions
  );

  client.start();
}

export function deactivate(): Thenable<void> | undefined {
  if (!client) {
    return undefined;
  }
  return client.stop();
}
