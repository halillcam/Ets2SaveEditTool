import 'dart:typed_data';

import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';
import '../../../catalog/data/catalog_models.dart';
import '../../../garage/data/garage_models.dart';
import '../../../shell/presentation/widgets/cad_primitives.dart';
import 'catalog_icon_thumbnail.dart';

/// Paint & Company Skins tab controlling base/flip/flake, 3-channel masks,
/// company skins, and per-accessory tint.
class PaintControlsTab extends StatefulWidget {
  const PaintControlsTab({
    super.key,
    required this.selectedAccessory,
    required this.companies,
    this.loadIconPng,
    required this.onApplyPaint,
    required this.onApplyCompanySkin,
    required this.onApplyAccessoryTint,
    required this.onClearAccessoryTint,
  });

  final AccessorySummary? selectedAccessory;
  final List<CompanyInfo> companies;
  final Future<Uint8List?> Function(String iconName)? loadIconPng;
  final void Function({
    required RgbColor baseColor,
    required RgbColor flipColor,
    required RgbColor flakeColor,
    required RgbColor maskRColor,
    required RgbColor maskGColor,
    required RgbColor maskBColor,
  }) onApplyPaint;
  final ValueChanged<CompanyInfo> onApplyCompanySkin;
  final ValueChanged<RgbColor> onApplyAccessoryTint;
  final VoidCallback onClearAccessoryTint;

  @override
  State<PaintControlsTab> createState() => _PaintControlsTabState();
}

class _PaintControlsTabState extends State<PaintControlsTab> {
  RgbColor _base = const RgbColor(r: 0.12, g: 0.14, b: 0.17);
  RgbColor _flip = const RgbColor(r: 0.23, g: 0.27, b: 0.32);
  RgbColor _flake = const RgbColor(r: 0.85, g: 0.85, b: 0.88);
  RgbColor _maskR = const RgbColor(r: 1.0, g: 0.55, b: 0.10);
  RgbColor _maskG = const RgbColor(r: 0.88, g: 0.89, b: 0.91);
  RgbColor _maskB = const RgbColor(r: 0.17, g: 0.71, b: 0.95);
  RgbColor _tint = const RgbColor(r: 1.0, g: 0.55, b: 0.10);

  @override
  Widget build(BuildContext context) {
    final acc = widget.selectedAccessory;

    return ListView(
      padding: AppPadding.md,
      children: [
        const Text(
          AppStrings.editorPaintBaseSection,
          style: AppTypography.titleSm,
        ),
        const SizedBox(height: AppSpacing.sm),
        _RgbChannelEditor(
          label: AppStrings.editorPaintBase,
          color: _base,
          onChanged: (c) => setState(() => _base = c),
        ),
        const SizedBox(height: AppSpacing.xs),
        _RgbChannelEditor(
          label: AppStrings.editorPaintFlip,
          color: _flip,
          onChanged: (c) => setState(() => _flip = c),
        ),
        const SizedBox(height: AppSpacing.xs),
        _RgbChannelEditor(
          label: AppStrings.editorPaintFlake,
          color: _flake,
          onChanged: (c) => setState(() => _flake = c),
        ),
        const SizedBox(height: AppSpacing.md),
        const Divider(),
        const SizedBox(height: AppSpacing.md),
        const Text(
          AppStrings.editorPaintMaskSection,
          style: AppTypography.titleSm,
        ),
        const SizedBox(height: AppSpacing.sm),
        _RgbChannelEditor(
          label: AppStrings.editorPaintMaskR,
          color: _maskR,
          onChanged: (c) => setState(() => _maskR = c),
        ),
        const SizedBox(height: AppSpacing.xs),
        _RgbChannelEditor(
          label: AppStrings.editorPaintMaskG,
          color: _maskG,
          onChanged: (c) => setState(() => _maskG = c),
        ),
        const SizedBox(height: AppSpacing.xs),
        _RgbChannelEditor(
          label: AppStrings.editorPaintMaskB,
          color: _maskB,
          onChanged: (c) => setState(() => _maskB = c),
        ),
        const SizedBox(height: AppSpacing.md),
        CadPrimaryButton(
          label: AppStrings.editorPaintApply,
          icon: Icons.format_paint,
          expanded: true,
          onPressed: () => widget.onApplyPaint(
            baseColor: _base,
            flipColor: _flip,
            flakeColor: _flake,
            maskRColor: _maskR,
            maskGColor: _maskG,
            maskBColor: _maskB,
          ),
        ),
        const SizedBox(height: AppSpacing.md),
        const Divider(),
        const SizedBox(height: AppSpacing.md),
        const Text(
          AppStrings.editorPaintTintSection,
          style: AppTypography.titleSm,
        ),
        const SizedBox(height: AppSpacing.xs),
        if (acc == null)
          const Text(
            AppStrings.editorPaintNoSelection,
            style: AppTypography.bodySm,
          )
        else ...[
          Text(
            '${acc.slotCategory} · ${acc.unitId}',
            style: AppTypography.monoSm,
            overflow: TextOverflow.ellipsis,
          ),
          const SizedBox(height: AppSpacing.sm),
          _RgbChannelEditor(
            label: 'Tint',
            color: _tint,
            onChanged: (c) => setState(() => _tint = c),
          ),
          const SizedBox(height: AppSpacing.sm),
          Row(
            children: [
              Expanded(
                child: CadSecondaryButton(
                  label: AppStrings.editorApplyTint,
                  icon: Icons.palette_outlined,
                  padding: AppPadding.buttonCompact,
                  onPressed: () => widget.onApplyAccessoryTint(_tint),
                ),
              ),
              const SizedBox(width: AppSpacing.xs),
              CadSecondaryButton(
                label: AppStrings.editorClearTint,
                padding: AppPadding.buttonCompact,
                onPressed: widget.onClearAccessoryTint,
              ),
            ],
          ),
        ],
        const SizedBox(height: AppSpacing.md),
        const Divider(),
        const SizedBox(height: AppSpacing.md),
        const Text(
          AppStrings.editorPaintCompanySection,
          style: AppTypography.titleSm,
        ),
        const SizedBox(height: AppSpacing.sm),
        if (widget.companies.isEmpty)
          const Text(
            'No company skins indexed yet.',
            style: AppTypography.bodySm,
          )
        else
          for (final company in widget.companies.take(12)) ...[
            InkWell(
              onTap: () => widget.onApplyCompanySkin(company),
              borderRadius: BorderRadius.circular(AppSizes.radiusSm),
              child: CadCard(
                padding: AppPadding.sm,
                radius: AppSizes.radiusSm,
                child: Row(
                  children: [
                    CatalogIconThumbnail(
                      iconName: company.trailerLook != null &&
                              company.trailerLook!.isNotEmpty
                          ? 'company/${company.trailerLook}'
                          : 'company/${company.companyId}',
                      slotCategory: 'company_paint',
                      loadIconPng: widget.loadIconPng,
                      width: AppSizes.companyIconSize,
                      height: AppSizes.companyIconSize,
                    ),
                    const SizedBox(width: AppSpacing.sm),
                    Expanded(
                      child: Text(
                        AppStrings.formatCatalogName(
                          company.name,
                          fallbackUnitName: company.companyId,
                        ),
                        style: AppTypography.bodySm.copyWith(
                          color: AppColors.onSurface,
                        ),
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                    const CadBadge(
                      label: 'Skin',
                      tone: CadBadgeTone.cyan,
                      monospace: true,
                      padding: AppPadding.chipTight,
                    ),
                  ],
                ),
              ),
            ),
            const SizedBox(height: AppSpacing.xs),
          ],
      ],
    );
  }
}

class _RgbChannelEditor extends StatefulWidget {
  const _RgbChannelEditor({
    required this.label,
    required this.color,
    required this.onChanged,
  });

  final String label;
  final RgbColor color;
  final ValueChanged<RgbColor> onChanged;

  @override
  State<_RgbChannelEditor> createState() => _RgbChannelEditorState();
}

class _RgbChannelEditorState extends State<_RgbChannelEditor> {
  bool _expanded = false;

  @override
  Widget build(BuildContext context) {
    final color = widget.color;
    final preview = Color.fromRGBO(
      (color.r.clamp(0.0, 1.0) * 255).round(),
      (color.g.clamp(0.0, 1.0) * 255).round(),
      (color.b.clamp(0.0, 1.0) * 255).round(),
      1.0,
    );

    return CadCard(
      padding: AppPadding.sm,
      radius: AppSizes.radiusSm,
      child: Column(
        children: [
          InkWell(
            onTap: () => setState(() => _expanded = !_expanded),
            child: Row(
              children: [
                Container(
                  width: AppSizes.swatchSm,
                  height: AppSizes.swatchSm,
                  decoration: BoxDecoration(
                    color: preview,
                    borderRadius: BorderRadius.circular(AppSizes.radiusSm),
                    border: Border.all(
                      color: AppColors.outline,
                      width: AppSizes.borderWidth,
                    ),
                  ),
                ),
                const SizedBox(width: AppSpacing.sm),
                Expanded(
                  child: Text(widget.label, style: AppTypography.bodySm),
                ),
                Text(
                  AppStrings.formatHexRgb(color.r, color.g, color.b),
                  style: AppTypography.monoSm,
                ),
              ],
            ),
          ),
          if (_expanded) ...[
            const SizedBox(height: AppSpacing.xs),
            _CompactSlider(
              channel: 'R',
              value: color.r,
              onChanged: (v) =>
                  widget.onChanged(RgbColor(r: v, g: color.g, b: color.b)),
            ),
            _CompactSlider(
              channel: 'G',
              value: color.g,
              onChanged: (v) =>
                  widget.onChanged(RgbColor(r: color.r, g: v, b: color.b)),
            ),
            _CompactSlider(
              channel: 'B',
              value: color.b,
              onChanged: (v) =>
                  widget.onChanged(RgbColor(r: color.r, g: color.g, b: v)),
            ),
          ],
        ],
      ),
    );
  }
}

class _CompactSlider extends StatelessWidget {
  const _CompactSlider({
    required this.channel,
    required this.value,
    required this.onChanged,
  });

  final String channel;
  final double value;
  final ValueChanged<double> onChanged;

  @override
  Widget build(BuildContext context) {
    return SizedBox(
      height: AppSizes.colorSliderHeight,
      child: Row(
        children: [
          SizedBox(
            width: 14,
            child: Text(channel, style: AppTypography.monoXs),
          ),
          Expanded(
            child: SliderTheme(
              data: SliderTheme.of(context).copyWith(
                trackHeight: 2,
                thumbShape: const RoundSliderThumbShape(enabledThumbRadius: 6),
                overlayShape: const RoundSliderOverlayShape(overlayRadius: 10),
                activeTrackColor: AppColors.primaryContainer,
                inactiveTrackColor: AppColors.outlineVariant,
                thumbColor: AppColors.primary,
              ),
              child: Slider(
                value: value.clamp(0.0, 1.0),
                onChanged: onChanged,
              ),
            ),
          ),
        ],
      ),
    );
  }
}
