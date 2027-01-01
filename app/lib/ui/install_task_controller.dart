import 'dart:async';

import 'package:flutter/foundation.dart';

import '../app_controller.dart';
import '../app_models.dart';
import '../src/rust/api/launch.dart' as rust_launch;
import '../src/rust/api/types.dart';
import 'neorf_widgets.dart';

class NeoRFInstallTaskController extends ChangeNotifier {
  NeoRFInstallTaskController({required this.controller});

  final AppController controller;

  bool _visible = false;
  bool _running = false;
  int? _taskId;
  String _title = '';
  String _stage = '';
  BigInt _downloaded = BigInt.zero;
  BigInt _total = BigInt.zero;
  double? _speed;
  String? _error;
  String? _result;
  StreamSubscription<rust_launch.NeoRFInstallerStreamEvent>? _subscription;

  bool get visible => _visible;
  bool get running => _running;
  bool get canCancel => _running && _taskId != null;
  String get title => _title;
  String get stage => _stage;
  BigInt get downloaded => _downloaded;
  BigInt get total => _total;
  double? get speed => _speed;
  String? get error => _error;
  String? get result => _result;
  double? get progress => _total > BigInt.zero
      ? (_downloaded.toDouble() / _total.toDouble()).clamp(0.0, 1.0)
      : null;

  Future<bool> start(NeoRFInstanceInfo instance) async {
    if (_running) {
      return false;
    }
    _visible = true;
    _running = true;
    _title = instance.name;
    _stage = '正在准备';
    _downloaded = BigInt.zero;
    _total = BigInt.zero;
    _speed = null;
    _error = null;
    _result = null;
    notifyListeners();
    try {
      final taskId = await rust_launch.neorfStartDownloadTask();
      _taskId = taskId;
      final options = neorfBuildLaunchOptions(controller.settings, instance);
      await _subscription?.cancel();
      _subscription = rust_launch
          .neorfPrepareInstallStream(
            options: options,
            accountJson: '',
            taskId: taskId,
          )
          .listen(
            _onEvent,
            onError: (Object error, StackTrace stackTrace) {
              _running = false;
              _taskId = null;
              _speed = null;
              _error = neorfErrorMessage(error);
              notifyListeners();
            },
          );
      return true;
    } catch (error) {
      _running = false;
      _taskId = null;
      _speed = null;
      _error = neorfErrorMessage(error);
      notifyListeners();
      return false;
    }
  }

  void _onEvent(rust_launch.NeoRFInstallerStreamEvent event) {
    switch (event) {
      case rust_launch.NeoRFInstallerStreamEvent_Event(:final event):
        _stage = neorfLaunchEventText(event);
        if (event is NeoRFLaunchEventView_Progress) {
          _downloaded = event.downloaded;
          _total = event.total;
        } else if (event is NeoRFLaunchEventView_Speed) {
          _speed = event.bytesPerSec;
        } else if (event is NeoRFLaunchEventView_Check) {
          _stage = '正在校验 ${event.checked}/${event.total}';
        } else if (event is NeoRFLaunchEventView_Resolve) {
          _stage = '正在解析加载器 ${event.done}/${event.total}';
        }
        notifyListeners();
      case rust_launch.NeoRFInstallerStreamEvent_Completed(:final message):
        _running = false;
        _taskId = null;
        _speed = null;
        _result = message;
        notifyListeners();
        unawaited(controller.reloadInstances());
      case rust_launch.NeoRFInstallerStreamEvent_Failed(:final message):
        _running = false;
        _taskId = null;
        _speed = null;
        _error = message;
        notifyListeners();
    }
  }

  Future<void> cancel() async {
    final taskId = _taskId;
    if (taskId == null) {
      return;
    }
    await rust_launch.neorfCancelDownloadTask(taskId: taskId);
    if (_running) {
      _stage = '正在取消';
      notifyListeners();
    }
  }

  void dismiss() {
    if (_running) {
      return;
    }
    _visible = false;
    _title = '';
    _stage = '';
    _downloaded = BigInt.zero;
    _total = BigInt.zero;
    _speed = null;
    _error = null;
    _result = null;
    notifyListeners();
  }

  @override
  void dispose() {
    final taskId = _taskId;
    if (_running && taskId != null) {
      unawaited(rust_launch.neorfCancelDownloadTask(taskId: taskId));
    }
    unawaited(_subscription?.cancel());
    super.dispose();
  }
}
