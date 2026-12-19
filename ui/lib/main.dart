import 'package:flutter/material.dart';

import 'app.dart';
import 'state/app_state.dart';
import 'state/settings.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final settings = await AppSettings.load();
  final state = AppState(settings);
  final bootstrap = state.init();
  runApp(BootstrapScreen(future: bootstrap, state: state));
}
