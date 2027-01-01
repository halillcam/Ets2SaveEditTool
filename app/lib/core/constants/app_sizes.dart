/// Centralized dimension, radius, icon, panel, and constraint constants.
abstract final class AppSizes {
  // Border radii matching DESIGN.md.
  static const double radiusSm = 4;
  static const double radiusDefault = 6;
  static const double radiusMd = 8;
  static const double radiusLg = 10;
  static const double radiusXl = 12;
  static const double radiusFull = 9999;

  // Hairline dividers and strokes.
  static const double borderWidth = 1;
  static const double borderWidthSelected = 1.5;
  static const double slotPinBorderWidth = 1.5;
  static const double dividerHeight = 16;

  // Shell layout.
  static const double navRailWidth = 64;
  static const double topBarHeight = 48;
  static const double editorLeftPanelWidth = 280;
  static const double editorRightPanelWidth = 320;
  static const double profileLeftColumnWidth = 296;
  static const double profileRightColumnWidth = 336;
  static const double garageRightPanelWidth = 304;
  static const double setupMaxWidth = 1160;

  // Icons & brand marks.
  static const double appLogoSize = 36;
  static const double navButtonSize = 44;
  static const double actionIconButtonSize = 32;
  static const double iconXs = 14;
  static const double iconSm = 16;
  static const double iconMd = 18;
  static const double iconLg = 24;
  static const double iconXl = 32;
  static const double statusDotSize = 8;
  static const double statusDotSmall = 6;

  // Interactive 3D slot pins.
  static const double slotPinSize = 18;
  static const double slotPinSelectedSize = 22;
  static const double slotPinHitSize = 32;
  static const double slotPinInnerDot = 6;
  static const double slotPinStackBadgeOffset = 14;
  static const double slotPinLabelOffsetY = 20;
  static const double hookupPinSize = 14;
  static const double hookupPinSelectedSize = 18;
  static const double hookupPinHitSize = 28;
  static const double tryOnBarMaxWidth = 620;

  // Cards, inputs, dialogs, swatches.
  static const double fleetCardMinWidth = 300;
  static const double fleetCardAspectRatio = 1.55;
  static const double fleetThumbHeight = 112;
  static const double swatchSm = 16;
  static const double swatchBarHeight = 24;
  static const double catalogIconWidth = 64;
  static const double catalogIconHeight = 36;
  static const double companyIconSize = 30;
  static const double progressBarHeight = 8;
  static const double searchFieldMaxWidth = 340;
  static const double statusMaxWidth = 420;
  static const double dialogMaxWidth = 680;
  static const double dialogCodeHeight = 240;
  static const double loadingIndicatorSize = 28;
  static const double loadingStrokeWidth = 2.5;
  static const double colorSliderHeight = 28;
  static const double tabIndicatorHeight = 30;
  static const double vehicleDropdownMaxWidth = 240;

  // Native viewport constraints.
  static const int minViewportExtent = 64;
  static const int maxViewportExtent = 4096;
}
