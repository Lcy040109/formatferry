import 'package:flutter/material.dart';

/// 轻量国际化：不引入代码生成，中英各一份实现，缺词在编译期就会报错。
abstract class Strings {
  const Strings();
  String get appName;
  String get tagline;
  String get navHome;
  String get navTools;
  String get navQueue;
  String get navHistory;
  String get navSettings;
  String get heroTitle;
  String get heroBody;
  String get dropHint;
  String get dropHintMobile;
  String get pickFiles;
  String get quickTools;
  String get seeAll;
  String get recent;
  String get noJobsYet;
  String get searchTools;
  String get allCategories;
  String get categoryVideo;
  String get categoryAudio;
  String get categoryImage;
  String get categoryPdf;
  String get categoryDocument;
  String get categoryEbook;
  String get categoryArchive;
  String get categoryOcr;
  String get unavailable;
  String get planned;
  String get toolMissing;
  String get platformUnsupported;
  String get convert;
  String get inputs;
  String get addFiles;
  String get clear;
  String get advanced;
  String get outputFormat;
  String get submit;
  String get queuedToast;
  String get queue;
  String get history;
  String get noActiveJobs;
  String get cancel;
  String get retry;
  String get remove;
  String get openOutput;
  String get share;
  String get logs;
  String get errorDetails;
  String get settings;
  String get appearance;
  String get themeMode;
  String get light;
  String get dark;
  String get system;
  String get accentColor;
  String get language;
  String get engineMode;
  String get modeLocal;
  String get modeLocalBody;
  String get modeLan;
  String get modeLanBody;
  String get modeSelfHost;
  String get modeSelfHostBody;
  String get serverUrl;
  String get serverToken;
  String get connectTest;
  String get connected;
  String get connectFailed;
  String get outputDir;
  String get choose;
  String get defaults;
  String get about;
  String get version;
  String get licenses;
  String get privacyTitle;
  String get privacyBody;
  String get capabilityMatrix;
  String get engines;
  String get operationsAvailable;
  String get qualityNote;
  String get noToolsForFile;
  String get selectOperation;
  String get params;
  String get priority;
  String get clearHistory;
  String get confirmClearHistory;
  String get yes;
  String get no;
  String get failed;
  String get succeeded;
  String get running;
  String get cancelled;
  String get pausedNotSupported;
  String get restartRequired;
  String get localEngineUnavailable;
  String get webNeedsServer;
  String get dropUnsupportedWeb;
  String get fileTooBig;
  String get scanDocument;
  String get camera;
  String get gallery;
  String get outputSavedTo;
  String get filterAll;
  String get filterActive;
  String get filterDone;
  String get filterFailed;
  String get emptyHistory;
  String get developer;
  String get progressUnknown;
}

class ZhStrings extends Strings {
  const ZhStrings();
  @override
  String get appName => 'FormatFerry';
  @override
  String get tagline => '格式无界，转换自由。';
  @override
  String get navHome => '首页';
  @override
  String get navTools => '全部工具';
  @override
  String get navQueue => '任务队列';
  @override
  String get navHistory => '历史记录';
  @override
  String get navSettings => '设置';
  @override
  String get heroTitle => '格式无界，转换自由';
  @override
  String get heroBody => '文档、PDF、音视频、图片、电子书、压缩包，一条流水线搞定。'
      '离线优先，不注册、不登录、不上传。';
  @override
  String get dropHint => '把文件拖到这里，自动识别格式并推荐可用的转换';
  @override
  String get dropHintMobile => '点击选择文件，或从相册/文件管理器导入';
  @override
  String get pickFiles => '选择文件';
  @override
  String get quickTools => '常用工具';
  @override
  String get seeAll => '查看全部';
  @override
  String get recent => '最近任务';
  @override
  String get noJobsYet => '还没有任务，先丢一个文件进来试试';
  @override
  String get searchTools => '搜索格式或操作，例如 pdf、压缩、ocr';
  @override
  String get allCategories => '全部';
  @override
  String get categoryVideo => '视频';
  @override
  String get categoryAudio => '音频';
  @override
  String get categoryImage => '图片';
  @override
  String get categoryPdf => 'PDF';
  @override
  String get categoryDocument => '文档';
  @override
  String get categoryEbook => '电子书';
  @override
  String get categoryArchive => '压缩包';
  @override
  String get categoryOcr => 'OCR';
  @override
  String get unavailable => '不可用';
  @override
  String get planned => '开发中';
  @override
  String get toolMissing => '缺少外部工具';
  @override
  String get platformUnsupported => '当前平台不支持';
  @override
  String get convert => '开始转换';
  @override
  String get inputs => '输入文件';
  @override
  String get addFiles => '添加文件';
  @override
  String get clear => '清空';
  @override
  String get advanced => '高级参数';
  @override
  String get outputFormat => '输出格式';
  @override
  String get submit => '加入队列';
  @override
  String get queuedToast => '已加入队列';
  @override
  String get queue => '队列';
  @override
  String get history => '历史';
  @override
  String get noActiveJobs => '队列是空的';
  @override
  String get cancel => '取消';
  @override
  String get retry => '重试';
  @override
  String get remove => '删除记录';
  @override
  String get openOutput => '打开产物';
  @override
  String get share => '分享';
  @override
  String get logs => '日志';
  @override
  String get errorDetails => '错误详情';
  @override
  String get settings => '设置';
  @override
  String get appearance => '外观';
  @override
  String get themeMode => '主题模式';
  @override
  String get light => '浅色';
  @override
  String get dark => '深色';
  @override
  String get system => '跟随系统';
  @override
  String get accentColor => '主题色';
  @override
  String get language => '语言';
  @override
  String get engineMode => '转换模式';
  @override
  String get modeLocal => '本地离线';
  @override
  String get modeLocalBody => '文件只在本机处理，使用内置 Rust 引擎，不联网。';
  @override
  String get modeLan => '局域网';
  @override
  String get modeLanBody => '连接同一网络里的电脑或 NAS，用它的算力转换。';
  @override
  String get modeSelfHost => '自托管';
  @override
  String get modeSelfHostBody => '连接你自己用 Docker 部署的 FormatFerry 服务。';
  @override
  String get serverUrl => '服务地址';
  @override
  String get serverToken => '访问令牌（可选）';
  @override
  String get connectTest => '测试连接';
  @override
  String get connected => '连接成功';
  @override
  String get connectFailed => '连接失败';
  @override
  String get outputDir => '输出目录';
  @override
  String get choose => '选择';
  @override
  String get defaults => '默认值';
  @override
  String get about => '关于';
  @override
  String get version => '版本';
  @override
  String get licenses => '开源许可证';
  @override
  String get privacyTitle => '隐私承诺';
  @override
  String get privacyBody => '无账号、无广告、无追踪。'
      '本地模式下文件不经过任何网络；局域网/自托管模式下文件只发送到你指定的服务器。';
  @override
  String get capabilityMatrix => '能力矩阵';
  @override
  String get engines => '引擎';
  @override
  String get operationsAvailable => '可用操作';
  @override
  String get qualityNote => '质量与限制说明';
  @override
  String get noToolsForFile => '没有可用于该文件的操作';
  @override
  String get selectOperation => '选择要执行的操作';
  @override
  String get params => '转换参数';
  @override
  String get priority => '优先级';
  @override
  String get clearHistory => '清空历史';
  @override
  String get confirmClearHistory => '只删除任务记录，不会删除你已经生成的产物文件。继续？';
  @override
  String get yes => '确定';
  @override
  String get no => '取消';
  @override
  String get failed => '失败';
  @override
  String get succeeded => '完成';
  @override
  String get running => '进行中';
  @override
  String get cancelled => '已取消';
  @override
  String get pausedNotSupported => '当前引擎不支持暂停，只能取消后重试';
  @override
  String get restartRequired => '切换模式后需要重新加载任务列表';
  @override
  String get localEngineUnavailable => '本机引擎加载失败，请检查原生库是否随安装包分发';
  @override
  String get webNeedsServer => '网页版由当前站点提供转换服务；如需连接其他局域网设备或自托管服务，再填写对应地址';
  @override
  String get dropUnsupportedWeb => '浏览器版请使用“选择文件”按钮';
  @override
  String get fileTooBig => '文件超过大小限制';
  @override
  String get scanDocument => '拍摄文档';
  @override
  String get camera => '相机';
  @override
  String get gallery => '相册';
  @override
  String get outputSavedTo => '产物已保存到';
  @override
  String get filterAll => '全部';
  @override
  String get filterActive => '进行中';
  @override
  String get filterDone => '已完成';
  @override
  String get filterFailed => '失败';
  @override
  String get emptyHistory => '暂无历史记录';
  @override
  String get developer => '开发者选项';
  @override
  String get progressUnknown => '引擎未提供进度，完成后会直接变成 100%';
}

class EnStrings extends Strings {
  const EnStrings();
  @override
  String get appName => 'FormatFerry';
  @override
  String get tagline => 'Transform Anything, Anywhere.';
  @override
  String get navHome => 'Home';
  @override
  String get navTools => 'All tools';
  @override
  String get navQueue => 'Queue';
  @override
  String get navHistory => 'History';
  @override
  String get navSettings => 'Settings';
  @override
  String get heroTitle => 'Conversion that stays on your device';
  @override
  String get heroBody => 'Documents, PDF, audio, video, images, ebooks and archives — '
      'one pipeline. Offline first, no account, no upload.';
  @override
  String get dropHint => 'Drop files here — we detect the format and suggest conversions';
  @override
  String get dropHintMobile => 'Tap to pick files, or import from the gallery';
  @override
  String get pickFiles => 'Choose files';
  @override
  String get quickTools => 'Quick tools';
  @override
  String get seeAll => 'See all';
  @override
  String get recent => 'Recent jobs';
  @override
  String get noJobsYet => 'No jobs yet — drop a file to start';
  @override
  String get searchTools => 'Search formats or operations, e.g. pdf, compress, ocr';
  @override
  String get allCategories => 'All';
  @override
  String get categoryVideo => 'Video';
  @override
  String get categoryAudio => 'Audio';
  @override
  String get categoryImage => 'Images';
  @override
  String get categoryPdf => 'PDF';
  @override
  String get categoryDocument => 'Documents';
  @override
  String get categoryEbook => 'Ebooks';
  @override
  String get categoryArchive => 'Archives';
  @override
  String get categoryOcr => 'OCR';
  @override
  String get unavailable => 'Unavailable';
  @override
  String get planned => 'Planned';
  @override
  String get toolMissing => 'Missing external tool';
  @override
  String get platformUnsupported => 'Not supported on this platform';
  @override
  String get convert => 'Convert';
  @override
  String get inputs => 'Input files';
  @override
  String get addFiles => 'Add files';
  @override
  String get clear => 'Clear';
  @override
  String get advanced => 'Advanced';
  @override
  String get outputFormat => 'Output format';
  @override
  String get submit => 'Add to queue';
  @override
  String get queuedToast => 'Queued';
  @override
  String get queue => 'Queue';
  @override
  String get history => 'History';
  @override
  String get noActiveJobs => 'Queue is empty';
  @override
  String get cancel => 'Cancel';
  @override
  String get retry => 'Retry';
  @override
  String get remove => 'Delete record';
  @override
  String get openOutput => 'Open output';
  @override
  String get share => 'Share';
  @override
  String get logs => 'Logs';
  @override
  String get errorDetails => 'Error details';
  @override
  String get settings => 'Settings';
  @override
  String get appearance => 'Appearance';
  @override
  String get themeMode => 'Theme';
  @override
  String get light => 'Light';
  @override
  String get dark => 'Dark';
  @override
  String get system => 'System';
  @override
  String get accentColor => 'Accent';
  @override
  String get language => 'Language';
  @override
  String get engineMode => 'Conversion mode';
  @override
  String get modeLocal => 'Local offline';
  @override
  String get modeLocalBody => 'Files are processed on this device by the built-in Rust engine.';
  @override
  String get modeLan => 'LAN';
  @override
  String get modeLanBody => 'Use a computer or NAS on the same network as the engine.';
  @override
  String get modeSelfHost => 'Self-hosted';
  @override
  String get modeSelfHostBody => 'Connect to your own Docker deployment of FormatFerry.';
  @override
  String get serverUrl => 'Server URL';
  @override
  String get serverToken => 'Access token (optional)';
  @override
  String get connectTest => 'Test connection';
  @override
  String get connected => 'Connected';
  @override
  String get connectFailed => 'Connection failed';
  @override
  String get outputDir => 'Output folder';
  @override
  String get choose => 'Choose';
  @override
  String get defaults => 'Defaults';
  @override
  String get about => 'About';
  @override
  String get version => 'Version';
  @override
  String get licenses => 'Open-source licenses';
  @override
  String get privacyTitle => 'Privacy';
  @override
  String get privacyBody => 'No account, no ads, no tracking. '
      'Local mode never touches the network; LAN/self-hosted modes only talk to the server you choose.';
  @override
  String get capabilityMatrix => 'Capability matrix';
  @override
  String get engines => 'Engines';
  @override
  String get operationsAvailable => 'operations available';
  @override
  String get qualityNote => 'Quality & limits';
  @override
  String get noToolsForFile => 'No operation accepts this file';
  @override
  String get selectOperation => 'Choose an operation';
  @override
  String get params => 'Parameters';
  @override
  String get priority => 'Priority';
  @override
  String get clearHistory => 'Clear history';
  @override
  String get confirmClearHistory =>
      'Only job records are deleted. Outputs you already produced stay on disk. Continue?';
  @override
  String get yes => 'Confirm';
  @override
  String get no => 'Cancel';
  @override
  String get failed => 'Failed';
  @override
  String get succeeded => 'Done';
  @override
  String get running => 'Running';
  @override
  String get cancelled => 'Cancelled';
  @override
  String get pausedNotSupported => 'This engine cannot pause — cancel and retry instead';
  @override
  String get restartRequired => 'Switching modes reloads the job list';
  @override
  String get localEngineUnavailable =>
      'Local engine failed to load. Check that the native library ships with the app.';
  @override
  String get webNeedsServer =>
      'The web build converts through the backend of this site. Set a URL only to connect to another LAN or self-hosted server.';
  @override
  String get dropUnsupportedWeb => 'Use the “Choose files” button in the browser';
  @override
  String get fileTooBig => 'File exceeds the size limit';
  @override
  String get scanDocument => 'Scan a document';
  @override
  String get camera => 'Camera';
  @override
  String get gallery => 'Gallery';
  @override
  String get outputSavedTo => 'Saved to';
  @override
  String get filterAll => 'All';
  @override
  String get filterActive => 'Active';
  @override
  String get filterDone => 'Done';
  @override
  String get filterFailed => 'Failed';
  @override
  String get emptyHistory => 'No history yet';
  @override
  String get developer => 'Developer';
  @override
  String get progressUnknown =>
      'The engine reports no interim progress; it jumps to 100% when verified.';
}

class StringsScope extends InheritedWidget {
  const StringsScope({super.key, required this.strings, required super.child});
  final Strings strings;

  static Strings of(BuildContext context) {
    final scope = context.dependOnInheritedWidgetOfExactType<StringsScope>();
    return scope?.strings ?? const ZhStrings();
  }

  @override
  bool updateShouldNotify(StringsScope old) => old.strings != strings;
}

extension StringsX on BuildContext {
  Strings get t => StringsScope.of(this);
}
