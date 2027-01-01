import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';
import '../../../shell/presentation/widgets/cad_primitives.dart';

/// Modal dialog for importing or exporting community SII accessory snippet blocks.
class SnippetDialog extends StatefulWidget {
  const SnippetDialog({
    super.key,
    required this.onImportSnippet,
    required this.onExportSnippet,
  });

  final Future<void> Function(String snippetText) onImportSnippet;
  final Future<String?> Function() onExportSnippet;

  @override
  State<SnippetDialog> createState() => _SnippetDialogState();
}

class _SnippetDialogState extends State<SnippetDialog> {
  bool _isExportTab = false;
  bool _isWorking = false;
  final TextEditingController _importController = TextEditingController();
  final TextEditingController _exportController = TextEditingController();

  @override
  void dispose() {
    _importController.dispose();
    _exportController.dispose();
    super.dispose();
  }

  Future<void> _loadExport() async {
    setState(() => _isWorking = true);
    try {
      final text = await widget.onExportSnippet();
      if (mounted && text != null) {
        _exportController.text = text;
      }
    } finally {
      if (mounted) {
        setState(() => _isWorking = false);
      }
    }
  }

  Future<void> _submitImport() async {
    final text = _importController.text.trim();
    if (text.isEmpty) {
      return;
    }
    setState(() => _isWorking = true);
    try {
      await widget.onImportSnippet(text);
      if (mounted) {
        Navigator.of(context).pop(true);
      }
    } finally {
      if (mounted) {
        setState(() => _isWorking = false);
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    return Dialog(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: AppSizes.dialogMaxWidth),
        child: Padding(
          padding: AppPadding.dialog,
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  const Icon(Icons.code, color: AppColors.primaryContainer),
                  const SizedBox(width: AppSpacing.sm),
                  const Expanded(
                    child: Text(
                      AppStrings.snippetDialogTitle,
                      style: AppTypography.headlineMd,
                    ),
                  ),
                  CadIconButton(
                    icon: Icons.close,
                    tooltip: AppStrings.actionClose,
                    onPressed: () => Navigator.of(context).pop(false),
                  ),
                ],
              ),
              const SizedBox(height: AppSpacing.md),
              Container(
                padding: AppPadding.xs,
                decoration: BoxDecoration(
                  color: AppColors.surfaceContainerLowest,
                  borderRadius: BorderRadius.circular(AppSizes.radiusSm),
                  border: Border.all(
                    color: AppColors.outlineVariant,
                    width: AppSizes.borderWidth,
                  ),
                ),
                child: Row(
                  children: [
                    Expanded(
                      child: _DialogTabButton(
                        label: AppStrings.snippetTabImport,
                        selected: !_isExportTab,
                        onTap: () => setState(() => _isExportTab = false),
                      ),
                    ),
                    const SizedBox(width: AppSpacing.xs),
                    Expanded(
                      child: _DialogTabButton(
                        label: AppStrings.snippetTabExport,
                        selected: _isExportTab,
                        onTap: () {
                          setState(() => _isExportTab = true);
                          if (_exportController.text.isEmpty) {
                            _loadExport();
                          }
                        },
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(height: AppSpacing.md),
              if (!_isExportTab) ...[
                const Text(
                  AppStrings.snippetImportHint,
                  style: AppTypography.bodySm,
                ),
                const SizedBox(height: AppSpacing.sm),
                SizedBox(
                  height: AppSizes.dialogCodeHeight,
                  child: TextField(
                    controller: _importController,
                    maxLines: null,
                    expands: true,
                    textAlignVertical: TextAlignVertical.top,
                    style: AppTypography.monoSm.copyWith(
                      color: AppColors.onSurface,
                    ),
                    decoration: cadInputDecoration(
                      hintText: 'vehicle_addon_accessory : ... { ... }',
                    ),
                  ),
                ),
                const SizedBox(height: AppSpacing.lg),
                Row(
                  mainAxisAlignment: MainAxisAlignment.end,
                  children: [
                    CadSecondaryButton(
                      label: AppStrings.actionCancel,
                      onPressed: () => Navigator.of(context).pop(false),
                    ),
                    const SizedBox(width: AppSpacing.sm),
                    CadPrimaryButton(
                      label: AppStrings.snippetImportAction,
                      icon: Icons.download,
                      onPressed: _isWorking ? null : _submitImport,
                    ),
                  ],
                ),
              ] else ...[
                SizedBox(
                  height: AppSizes.dialogCodeHeight,
                  child: TextField(
                    controller: _exportController,
                    readOnly: true,
                    maxLines: null,
                    expands: true,
                    textAlignVertical: TextAlignVertical.top,
                    style: AppTypography.monoSm.copyWith(
                      color: AppColors.onSurface,
                    ),
                    decoration: cadInputDecoration(
                      hintText: 'Click Refresh Export to generate SII text...',
                    ),
                  ),
                ),
                const SizedBox(height: AppSpacing.lg),
                Row(
                  mainAxisAlignment: MainAxisAlignment.end,
                  children: [
                    CadSecondaryButton(
                      label: AppStrings.snippetGenerateExport,
                      icon: Icons.refresh,
                      onPressed: _isWorking ? null : _loadExport,
                    ),
                    const SizedBox(width: AppSpacing.sm),
                    CadPrimaryButton(
                      label: AppStrings.actionCopy,
                      icon: Icons.copy,
                      onPressed: () async {
                        await Clipboard.setData(
                          ClipboardData(text: _exportController.text),
                        );
                        if (context.mounted) {
                          ScaffoldMessenger.of(context).showSnackBar(
                            const SnackBar(
                              content: Text(AppStrings.actionCopied),
                            ),
                          );
                        }
                      },
                    ),
                  ],
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

class _DialogTabButton extends StatelessWidget {
  const _DialogTabButton({
    required this.label,
    required this.selected,
    required this.onTap,
  });

  final String label;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return Material(
      color: selected
          ? AppColors.surfaceContainerHigh
          : AppColors.transparent,
      borderRadius: BorderRadius.circular(AppSizes.radiusSm),
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(AppSizes.radiusSm),
        child: Padding(
          padding: AppPadding.buttonCompact,
          child: Center(
            child: Text(
              label,
              style: AppTypography.labelSm.copyWith(
                color: selected
                    ? AppColors.onSurface
                    : AppColors.onSurfaceVariant,
              ),
            ),
          ),
        ),
      ),
    );
  }
}
