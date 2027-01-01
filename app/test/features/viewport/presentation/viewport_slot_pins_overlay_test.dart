import 'package:ets2_save_editor/core/theme/app_theme.dart';
import 'package:ets2_save_editor/features/viewport/data/viewport_repository.dart';
import 'package:ets2_save_editor/features/viewport/presentation/widgets/viewport_slot_pins_overlay.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  testWidgets(
      'ViewportSlotPinsOverlay renders stacked badge, hides behind-camera pins, and handles tap',
      (tester) async {
    ViewportSlotPin? tapped;

    const pins = [
      ViewportSlotPin(
        slotCategory: 'b_grill',
        locatorName: 'b_grill',
        u: 0.4,
        v: 0.5,
        depth: 0.4,
        inFront: true,
        isInterior: false,
        mountedCount: 2,
        isStacked: true,
      ),
      ViewportSlotPin(
        slotCategory: 'r_grill',
        locatorName: 'r_grill',
        u: 0.6,
        v: 0.3,
        depth: 0.5,
        inFront: true,
        isInterior: false,
        mountedCount: 1,
        isStacked: false,
      ),
      ViewportSlotPin(
        slotCategory: 'sunshld',
        locatorName: 'sunshld',
        u: 0.5,
        v: 0.4,
        depth: -0.2,
        inFront: false,
        isInterior: false,
        mountedCount: 2,
        isStacked: true,
      ),
    ];

    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.cadStudio(),
        home: Scaffold(
          body: SizedBox(
            width: 800,
            height: 600,
            child: ViewportSlotPinsOverlay(
              pins: pins,
              selectedSlotCategory: 'b_grill',
              onPinTap: (pin) => tapped = pin,
            ),
          ),
        ),
      ),
    );

    expect(find.byKey(const ValueKey('slot_pin_b_grill_b_grill')), findsOneWidget);
    expect(find.byKey(const ValueKey('slot_pin_r_grill_r_grill')), findsOneWidget);
    expect(find.byKey(const ValueKey('slot_pin_sunshld_sunshld')), findsNothing);
    expect(find.text('2x'), findsOneWidget);

    await tester.tap(find.byKey(const ValueKey('slot_pin_r_grill_r_grill')));
    await tester.pump();
    expect(tapped?.slotCategory, 'r_grill');
  });
}
