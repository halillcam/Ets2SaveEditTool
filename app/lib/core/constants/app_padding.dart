import 'package:flutter/widgets.dart';

import 'app_spacing.dart';

/// Centralized `EdgeInsets` constants built from [AppSpacing].
abstract final class AppPadding {
  static const EdgeInsets none = EdgeInsets.zero;
  static const EdgeInsets xxs = EdgeInsets.all(AppSpacing.xxs);
  static const EdgeInsets xs = EdgeInsets.all(AppSpacing.xs);
  static const EdgeInsets sm = EdgeInsets.all(AppSpacing.sm);
  static const EdgeInsets md = EdgeInsets.all(AppSpacing.md);
  static const EdgeInsets lg = EdgeInsets.all(AppSpacing.lg);
  static const EdgeInsets xl = EdgeInsets.all(AppSpacing.xl);

  static const EdgeInsets page = EdgeInsets.all(AppSpacing.pageMargin);
  static const EdgeInsets navRail = EdgeInsets.symmetric(
    vertical: AppSpacing.lg,
  );
  static const EdgeInsets navRailItems = EdgeInsets.symmetric(
    horizontal: AppSpacing.sm,
  );
  static const EdgeInsets topBar = EdgeInsets.symmetric(
    horizontal: AppSpacing.lg,
  );
  static const EdgeInsets topBarWide = EdgeInsets.symmetric(
    horizontal: AppSpacing.xl,
  );

  static const EdgeInsets hudBar = EdgeInsets.symmetric(
    horizontal: AppSpacing.md,
    vertical: AppSpacing.sm,
  );
  static const EdgeInsets hudPill = EdgeInsets.symmetric(
    horizontal: AppSpacing.sm,
    vertical: AppSpacing.xs,
  );
  static const EdgeInsets chip = EdgeInsets.symmetric(
    horizontal: AppSpacing.sm,
    vertical: AppSpacing.xs,
  );
  static const EdgeInsets chipTight = EdgeInsets.symmetric(
    horizontal: AppSpacing.xs,
    vertical: AppSpacing.xxs,
  );
  static const EdgeInsets buttonPrimary = EdgeInsets.symmetric(
    horizontal: AppSpacing.lg,
    vertical: AppSpacing.sm,
  );
  static const EdgeInsets buttonSecondary = EdgeInsets.symmetric(
    horizontal: AppSpacing.md,
    vertical: AppSpacing.sm,
  );
  static const EdgeInsets buttonCompact = EdgeInsets.symmetric(
    horizontal: AppSpacing.md,
    vertical: AppSpacing.xs,
  );
  static const EdgeInsets inputField = EdgeInsets.symmetric(
    horizontal: AppSpacing.md,
    vertical: AppSpacing.sm,
  );
  static const EdgeInsets inputCompact = EdgeInsets.symmetric(
    horizontal: AppSpacing.sm,
    vertical: AppSpacing.xs,
  );
  static const EdgeInsets panelHeader = EdgeInsets.symmetric(
    horizontal: AppSpacing.md,
    vertical: AppSpacing.sm,
  );
  static const EdgeInsets sectionHorizontal = EdgeInsets.symmetric(
    horizontal: AppSpacing.md,
  );
  static const EdgeInsets treeIndent = EdgeInsets.only(
    left: AppSpacing.lg,
  );
  static const EdgeInsets treeBorderIndent = EdgeInsets.only(
    left: AppSpacing.xs,
  );
  static const EdgeInsets dialog = EdgeInsets.all(AppSpacing.xl);
  static const EdgeInsets viewportReticleInset = EdgeInsets.all(AppSpacing.lg);
  static const EdgeInsets overlayEdge = EdgeInsets.all(AppSpacing.md);
  static const EdgeInsets bottomMd = EdgeInsets.only(bottom: AppSpacing.md);
  static const EdgeInsets horizontalXxs = EdgeInsets.symmetric(
    horizontal: AppSpacing.xxs,
  );
  static const EdgeInsets horizontalXs = EdgeInsets.symmetric(
    horizontal: AppSpacing.xs,
  );
  static const EdgeInsets verticalXxs = EdgeInsets.symmetric(
    vertical: AppSpacing.xxs,
  );
  static const EdgeInsets treeGroupBody = EdgeInsets.only(
    left: AppSpacing.md,
    right: AppSpacing.sm,
    bottom: AppSpacing.sm,
  );
  static const EdgeInsets hookupList = EdgeInsets.only(
    left: AppSpacing.sm,
    bottom: AppSpacing.xs,
  );
}
