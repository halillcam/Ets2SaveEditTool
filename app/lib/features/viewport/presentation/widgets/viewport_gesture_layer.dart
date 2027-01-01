import 'package:flutter/gestures.dart';
import 'package:flutter/widgets.dart';

/// Translates mouse drag and wheel input into orbit, pan, and zoom callbacks.
class ViewportGestureLayer extends StatelessWidget {
  const ViewportGestureLayer({
    super.key,
    required this.onOrbit,
    required this.onPan,
    required this.onZoom,
    required this.child,
  });

  final void Function(double deltaX, double deltaY) onOrbit;
  final void Function(double deltaX, double deltaY) onPan;
  final void Function(double scrollDelta) onZoom;
  final Widget child;

  void _handlePointerMove(PointerMoveEvent event) {
    if (event.buttons & kPrimaryMouseButton != 0) {
      onOrbit(event.delta.dx, event.delta.dy);
    } else if (event.buttons & kSecondaryMouseButton != 0) {
      onPan(event.delta.dx, event.delta.dy);
    }
  }

  void _handlePointerSignal(PointerSignalEvent event) {
    if (event is PointerScrollEvent) {
      onZoom(event.scrollDelta.dy);
    }
  }

  @override
  Widget build(BuildContext context) {
    return Listener(
      behavior: HitTestBehavior.opaque,
      onPointerMove: _handlePointerMove,
      onPointerSignal: _handlePointerSignal,
      child: child,
    );
  }
}
