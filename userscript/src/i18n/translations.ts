export type SupportedLocale = "en-US" | "pt-BR";

export interface TranslationDictionary {
  appName: string;
  bridgeOnline: string;
  bridgeOffline: string;
  bridgeUnpaired: string;
  pairBridge: string;
  pairingTitle: string;
  pairingSubtitle: string;
  pairingCodeLabel: string;
  pairingPlaceholder: string;
  pairingConnect: string;
  pairingHintCli: string;
  quickUrlPlaceholder: string;
  modeAuto: string;
  modeAudio: string;
  modeMute: string;
  downloadNow: string;
  inspectMedia: string;
  downloadCurrentPage: string;
  tabQueue: string;
  tabBulk: string;
  tabHistory: string;
  tabDependencies: string;
  tabSettings: string;
  tabDiagnostics: string;
  queueEmptyTitle: string;
  queueEmptyDesc: string;
  pauseQueue: string;
  resumeQueue: string;
  retryFailed: string;
  clearFailed: string;
  clearCompleted: string;
  removeItem: string;
  cancelAll: string;
  openFile: string;
  openFolder: string;
  cancel: string;
  retry: string;
  directUrlsTitle: string;
  directUrlsSubtitle: string;
  canonicalUrlLabel: string;
  copyUrl: string;
  copied: string;
  openRawStream: string;
  formatsTab: string;
  galleryTab: string;
  selectAll: string;
  downloadSelected: string;
  bulkTitle: string;
  bulkDescription: string;
  bulkPlaceholder: string;
  importTxt: string;
  exportList: string;
  submitBatch: string;
  historyEmpty: string;
  clearHistory: string;
  depsTitle: string;
  depsCheckUpdates: string;
  depsUpdateAll: string;
  depsInstall: string;
  depsUpdate: string;
  depsInstalled: string;
  depsMissing: string;
  depsAutoUpdateLabel: string;
  depsUpdateBanner: string;
  settingsPort: string;
  settingsTheme: string;
  settingsLanguage: string;
  settingsMaxConcurrent: string;
  settingsPrivateMode: string;
  settingsPreventDuplicates: string;
  settingsSave: string;
  settingsSaved: string;
  settingsRevokeToken: string;
  diagnosticsExport: string;
  shortcutHint: string;
  overlayDownloadVideo: string;
  overlayDownloadImage: string;
  overlayDownloadGallery: string;
  overlayDownloadMedia: string;
  overlayBestBadge: string;
  overlayPlaybackQuality: string;
  overlayQueued: string;
  overlayBestAuto: string;
  overlayOriginalImage: string;
  overlayAllGalleryImages: string;
  overlayImagePng: string;
  overlayImageJpg: string;
  overlayImageWebp: string;
  overlayMp41080: string;
  overlayMp4720: string;
  overlayLoadingQualities: string;
  overlayAvailableQualities: string;
  overlayAudioOnly: string;
  overlayInspectUrls: string;
  overlaySwitchCorner: string;
  overlayHideOnMedia: string;
  settingsLauncher: string;
  launcherCompact: string;
  launcherHidden: string;
  launcherHint: string;
  settingsOverlayCorner: string;
  settingsOverlaySize: string;
  overlaySizeAuto: string;
  overlaySizeCompact: string;
  overlaySizeFull: string;
  cornerTopRight: string;
  cornerTopLeft: string;
  cornerDisabled: string;
}

export const TRANSLATIONS: Record<SupportedLocale, TranslationDictionary> = {
  "en-US": {
    appName: "SocialDL",
    bridgeOnline: "Bridge Connected",
    bridgeOffline: "Bridge Offline",
    bridgeUnpaired: "Pairing Required",
    pairBridge: "Pair Bridge",
    pairingTitle: "Pair with Local Rust Bridge",
    pairingSubtitle:
      "Enter the single-use pairing code shown in your local SocialDL console or generated with `socialdl pair`.",
    pairingCodeLabel: "One-Time Pairing Code",
    pairingPlaceholder: "XXXX-XXXX",
    pairingConnect: "Verify & Pair",
    pairingHintCli: "Run `socialdl` or `socialdl pair` locally to get a fresh code.",
    quickUrlPlaceholder: "Paste any supported social URL or use current page...",
    modeAuto: "Auto (Best)",
    modeAudio: "Audio",
    modeMute: "Mute Video",
    downloadNow: "Download",
    inspectMedia: "Inspect & URLs",
    downloadCurrentPage: "Use Current Page",
    tabQueue: "Queue",
    tabBulk: "Bulk",
    tabHistory: "History",
    tabDependencies: "Tools",
    tabSettings: "Settings",
    tabDiagnostics: "Doctor",
    queueEmptyTitle: "No active downloads",
    queueEmptyDesc:
      "Click any contextual Download pill on a post, or paste a URL above to start downloading locally.",
    pauseQueue: "Pause Queue",
    resumeQueue: "Resume Queue",
    retryFailed: "Retry Failed",
    clearFailed: "Clear Failed",
    clearCompleted: "Clear Done",
    removeItem: "Remove item",
    cancelAll: "Cancel All",
    openFile: "Open",
    openFolder: "Folder",
    cancel: "Cancel",
    retry: "Retry",
    directUrlsTitle: "Resolved Original & Direct Stream URLs",
    directUrlsSubtitle:
      "Direct media endpoints extracted locally (Cobalt / TikWM style). Copy or open raw streams, or let SocialDL mux and save locally.",
    canonicalUrlLabel: "Clean Canonical URL",
    copyUrl: "Copy URL",
    copied: "Copied",
    openRawStream: "Open Stream",
    formatsTab: "Streams & Formats",
    galleryTab: "Gallery Items",
    selectAll: "Select All",
    downloadSelected: "Download Selected",
    bulkTitle: "Batch URL Downloader",
    bulkDescription:
      "Paste one social URL per line or import a .txt list. Duplicate URLs are filtered automatically.",
    bulkPlaceholder: "https://www.youtube.com/watch?v=...\nhttps://x.com/user/status/...",
    importTxt: "Import .TXT",
    exportList: "Export .TXT",
    submitBatch: "Queue Batch",
    historyEmpty: "No completed downloads recorded yet.",
    clearHistory: "Clear History",
    depsTitle: "Local Tools & Auto-Updater",
    depsCheckUpdates: "Check Updates",
    depsUpdateAll: "Update All",
    depsInstall: "Install Portable",
    depsUpdate: "Update Now",
    depsInstalled: "Ready",
    depsMissing: "Not Found",
    depsAutoUpdateLabel: "Auto-update SocialDL-managed portable tools when idle",
    depsUpdateBanner: "Updates are available for your local media tools.",
    settingsPort: "Local Bridge Port",
    settingsTheme: "Appearance",
    settingsLanguage: "Interface Language",
    settingsMaxConcurrent: "Concurrent Downloads",
    settingsPrivateMode: "Private Mode (disable persistent download history)",
    settingsPreventDuplicates: "Prevent duplicate downloads of existing files",
    settingsSave: "Save Preferences",
    settingsSaved: "Preferences saved",
    settingsRevokeToken: "Unpair This Browser",
    diagnosticsExport: "Export Sanitized JSON Report",
    shortcutHint: "Alt+Shift+D toggles panel",
    overlayDownloadVideo: "Download video",
    overlayDownloadImage: "Download image",
    overlayDownloadGallery: "Download gallery",
    overlayDownloadMedia: "Download media",
    overlayBestBadge: "Best",
    overlayPlaybackQuality: "Playback resolution",
    overlayQueued: "Added to queue",
    overlayBestAuto: "Best quality (Max · No Watermark)",
    overlayOriginalImage: "Original resolution (Best)",
    overlayAllGalleryImages: "Download entire gallery",
    overlayImagePng: "Convert to PNG",
    overlayImageJpg: "Convert to JPG",
    overlayImageWebp: "Convert to WebP",
    overlayMp41080: "1080p HD (MP4)",
    overlayMp4720: "720p (MP4)",
    overlayLoadingQualities: "Loading available qualities...",
    overlayAvailableQualities: "Available Qualities",
    overlayAudioOnly: "Audio only",
    overlayInspectUrls: "Inspect streams & direct URLs",
    overlaySwitchCorner: "Move button to opposite corner",
    overlayHideOnMedia: "Hide button on this media",
    settingsLauncher: "Workspace launcher",
    launcherCompact: "Compact icon",
    launcherHidden: "Hidden",
    launcherHint: "Open SocialDL from the userscript manager menu or press Alt+Shift+D.",
    settingsOverlayCorner: "Video Corner Overlay Position",
    settingsOverlaySize: "Overlay Button Size",
    overlaySizeAuto: "Auto (Compact on small media)",
    overlaySizeCompact: "Always Compact (Icon only)",
    overlaySizeFull: "Always Full Pill",
    cornerTopRight: "Top-Right Corner",
    cornerTopLeft: "Top-Left Corner",
    cornerDisabled: "Disabled",
  },
  "pt-BR": {
    appName: "SocialDL",
    bridgeOnline: "Bridge Conectado",
    bridgeOffline: "Bridge Offline",
    bridgeUnpaired: "Pareamento Necessário",
    pairBridge: "Parear Bridge",
    pairingTitle: "Parear com o Rust Bridge Local",
    pairingSubtitle:
      "Digite o código único exibido no terminal do SocialDL ou gerado com `socialdl pair`.",
    pairingCodeLabel: "Código de Pareamento",
    pairingPlaceholder: "XXXX-XXXX",
    pairingConnect: "Verificar e Parear",
    pairingHintCli: "Execute `socialdl` ou `socialdl pair` localmente para gerar um código.",
    quickUrlPlaceholder: "Cole uma URL suportada ou use a página atual...",
    modeAuto: "Auto (Melhor)",
    modeAudio: "Áudio",
    modeMute: "Vídeo Mudo",
    downloadNow: "Baixar",
    inspectMedia: "Inspecionar e URLs",
    downloadCurrentPage: "Usar Página Atual",
    tabQueue: "Fila",
    tabBulk: "Lote",
    tabHistory: "Histórico",
    tabDependencies: "Ferramentas",
    tabSettings: "Ajustes",
    tabDiagnostics: "Diagnóstico",
    queueEmptyTitle: "Nenhum download ativo",
    queueEmptyDesc:
      "Clique no botão de download em uma publicação ou cole uma URL acima para baixar localmente.",
    pauseQueue: "Pausar Fila",
    resumeQueue: "Retomar Fila",
    retryFailed: "Repetir Falhas",
    clearFailed: "Limpar Falhas",
    clearCompleted: "Limpar Concluídos",
    removeItem: "Remover item",
    cancelAll: "Cancelar Tudo",
    openFile: "Abrir",
    openFolder: "Pasta",
    cancel: "Cancelar",
    retry: "Repetir",
    directUrlsTitle: "URLs Originais e Streams Diretos",
    directUrlsSubtitle:
      "Links diretos extraídos localmente (estilo Cobalt / TikWM). Copie, abra o stream original ou baixe via SocialDL.",
    canonicalUrlLabel: "URL Canônica Limpa",
    copyUrl: "Copiar URL",
    copied: "Copiado",
    openRawStream: "Abrir Stream",
    formatsTab: "Formatos e Codecs",
    galleryTab: "Itens da Galeria",
    selectAll: "Selecionar Tudo",
    downloadSelected: "Baixar Selecionados",
    bulkTitle: "Download em Lote (Bulk)",
    bulkDescription:
      "Cole uma URL por linha ou importe um arquivo .txt. Links repetidos são filtrados automaticamente.",
    bulkPlaceholder: "https://www.youtube.com/watch?v=...\nhttps://x.com/user/status/...",
    importTxt: "Importar .TXT",
    exportList: "Exportar .TXT",
    submitBatch: "Enviar para Fila",
    historyEmpty: "Nenhum download concluído no histórico.",
    clearHistory: "Limpar Histórico",
    depsTitle: "Ferramentas Locais e Atualizador",
    depsCheckUpdates: "Verificar Atualizações",
    depsUpdateAll: "Atualizar Tudo",
    depsInstall: "Instalar Portátil",
    depsUpdate: "Atualizar Agora",
    depsInstalled: "Pronto",
    depsMissing: "Ausente",
    depsAutoUpdateLabel: "Atualizar ferramentas gerenciadas automaticamente em repouso",
    depsUpdateBanner: "Há atualizações disponíveis para suas ferramentas locais.",
    settingsPort: "Porta do Bridge Local",
    settingsTheme: "Aparência",
    settingsLanguage: "Idioma da Interface",
    settingsMaxConcurrent: "Downloads Simultâneos",
    settingsPrivateMode: "Modo Privado (não gravar histórico persistente)",
    settingsPreventDuplicates: "Prevenir downloads duplicados de arquivos existentes",
    settingsSave: "Salvar Preferências",
    settingsSaved: "Preferências salvas",
    settingsRevokeToken: "Desparear Este Navegador",
    diagnosticsExport: "Exportar Relatório Sanitizado JSON",
    shortcutHint: "Alt+Shift+D abre/fecha o painel",
    overlayDownloadVideo: "Baixar vídeo",
    overlayDownloadImage: "Baixar imagem",
    overlayDownloadGallery: "Baixar galeria",
    overlayDownloadMedia: "Baixar mídia",
    overlayBestBadge: "Melhor",
    overlayPlaybackQuality: "Resolução em reprodução",
    overlayQueued: "Na fila",
    overlayBestAuto: "Melhor qualidade (Máx · Sem Marca)",
    overlayOriginalImage: "Resolução original (Melhor)",
    overlayAllGalleryImages: "Baixar galeria inteira",
    overlayImagePng: "Converter para PNG",
    overlayImageJpg: "Converter para JPG",
    overlayImageWebp: "Converter para WebP",
    overlayMp41080: "1080p HD (MP4)",
    overlayMp4720: "720p (MP4)",
    overlayLoadingQualities: "Carregando qualidades disponíveis...",
    overlayAvailableQualities: "Qualidades Disponíveis",
    overlayAudioOnly: "Somente áudio",
    overlayInspectUrls: "Inspecionar streams e URLs diretas",
    overlaySwitchCorner: "Mover botão para o outro canto",
    overlayHideOnMedia: "Ocultar botão nesta mídia",
    settingsLauncher: "Atalho do painel",
    launcherCompact: "Ícone discreto",
    launcherHidden: "Oculto",
    launcherHint: "Abra o SocialDL pelo menu do gerenciador de userscripts ou pressione Alt+Shift+D.",
    settingsOverlayCorner: "Posição do Botão Sobre Vídeos",
    settingsOverlaySize: "Tamanho do Botão Flutuante",
    overlaySizeAuto: "Automático (Compacto em mídias menores)",
    overlaySizeCompact: "Sempre Compacto (Só ícone)",
    overlaySizeFull: "Sempre Completo",
    cornerTopRight: "Canto Superior Direito",
    cornerTopLeft: "Canto Superior Esquerdo",
    cornerDisabled: "Desativado",
  },
};
