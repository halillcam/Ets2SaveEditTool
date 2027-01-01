import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';
import '../../../garage/data/garage_models.dart';
import '../../../garage/presentation/widgets/vehicle_helpers.dart';
import '../../../shell/presentation/widgets/cad_primitives.dart';
import '../../data/editor_models.dart';

/// Modal dialog exporting the active vehicle's combo as a `schema_version: 1` JSON preset.
class ExportPresetDialog extends StatefulWidget {
  const ExportPresetDialog({
    super.key,
    required this.vehicle,
    required this.onSavePresetFile,
  });

  final VehicleSummary vehicle;
  final Future<String> Function({
    required String fileName,
    required String jsonText,
  }) onSavePresetFile;

  @override
  State<ExportPresetDialog> createState() => _ExportPresetDialogState();
}

class _ExportPresetDialogState extends State<ExportPresetDialog> {
  late final TextEditingController _nameController;
  late final TextEditingController _descController;
  late final TextEditingController _jsonController;
  bool _saving = false;
  String? _error;

  @override
  void initState() {
    super.initState();
    final title = '${VehicleDisplayHelper.displayTitle(widget.vehicle)} Combo';
    _nameController = TextEditingController(text: title);
    _descController = TextEditingController();
    _jsonController = TextEditingController();
    _rebuildJson();
  }

  @override
  void dispose() {
    _nameController.dispose();
    _descController.dispose();
    _jsonController.dispose();
    super.dispose();
  }

  void _rebuildJson() {
    _jsonController.text = PresetJsonCodec.encodeVehicleCombo(
      vehicle: widget.vehicle,
      name: _nameController.text,
      description: _descController.text,
    );
  }

  Future<void> _saveToFile() async {
    setState(() {
      _saving = true;
      _error = null;
    });
    try {
      final rawName = _nameController.text.trim().isEmpty
          ? 'custom_combo'
          : _nameController.text.trim();
      final savedPath = await widget.onSavePresetFile(
        fileName: '$rawName.json',
        jsonText: _jsonController.text,
      );
      if (mounted) {
        Navigator.of(context).pop(savedPath);
      }
    } catch (error) {
      if (mounted) {
        setState(() {
          _error = error.toString();
          _saving = false;
        });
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
                  const Icon(Icons.upload_file, color: AppColors.primaryContainer),
                  const SizedBox(width: AppSpacing.sm),
                  const Expanded(
                    child: Text(
                      AppStrings.editorPresetExportTitle,
                      style: AppTypography.headlineMd,
                    ),
                  ),
                  CadIconButton(
                    icon: Icons.close,
                    tooltip: AppStrings.actionClose,
                    onPressed: () => Navigator.of(context).pop(),
                  ),
                ],
              ),
              const SizedBox(height: AppSpacing.md),
              TextField(
                controller: _nameController,
                style: AppTypography.bodySm.copyWith(color: AppColors.onSurface),
                decoration: cadInputDecoration(
                  hintText: AppStrings.editorPresetNameHint,
                  dense: true,
                ),
                onChanged: (_) => setState(_rebuildJson),
              ),
              const SizedBox(height: AppSpacing.sm),
              TextField(
                controller: _descController,
                style: AppTypography.bodySm.copyWith(color: AppColors.onSurface),
                decoration: cadInputDecoration(
                  hintText: AppStrings.editorPresetDescHint,
                  dense: true,
                ),
                onChanged: (_) => setState(_rebuildJson),
              ),
              const SizedBox(height: AppSpacing.sm),
              SizedBox(
                height: AppSizes.dialogCodeHeight,
                child: TextField(
                  controller: _jsonController,
                  readOnly: true,
                  maxLines: null,
                  expands: true,
                  textAlignVertical: TextAlignVertical.top,
                  style: AppTypography.monoSm.copyWith(
                    color: AppColors.onSurface,
                  ),
                  decoration: cadInputDecoration(hintText: '{ ... }'),
                ),
              ),
              if (_error != null) ...[
                const SizedBox(height: AppSpacing.sm),
                Text(
                  _error!,
                  style: AppTypography.bodySm.copyWith(color: AppColors.error),
                ),
              ],
              const SizedBox(height: AppSpacing.lg),
              Row(
                mainAxisAlignment: MainAxisAlignment.end,
                children: [
                  CadSecondaryButton(
                    label: AppStrings.actionCopy,
                    icon: Icons.copy,
                    onPressed: () async {
                      await Clipboard.setData(
                        ClipboardData(text: _jsonController.text),
                      );
                      if (context.mounted) {
                        ScaffoldMessenger.of(context).showSnackBar(
                          const SnackBar(content: Text(AppStrings.actionCopied)),
                        );
                      }
                    },
                  ),
                  const SizedBox(width: AppSpacing.sm),
                  CadPrimaryButton(
                    label: AppStrings.editorPresetSaveJson,
                    icon: Icons.save_outlined,
                    onPressed: _saving ? null : _saveToFile,
                  ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// Modal dialog validating and applying a pasted JSON preset collection.
class ImportPresetDialog extends StatefulWidget {
  const ImportPresetDialog({
    super.key,
    required this.onImportAndApply,
  });

  final Future<void> Function(String jsonText) onImportAndApply;

  @override
  State<ImportPresetDialog> createState() => _ImportPresetDialogState();
}

class _ImportPresetDialogState extends State<ImportPresetDialog> {
  final TextEditingController _jsonController = TextEditingController();
  bool _applying = false;
  String? _error;

  @override
  void dispose() {
    _jsonController.dispose();
    super.dispose();
  }

  Future<void> _submit() async {
    final text = _jsonController.text.trim();
    if (text.isEmpty) {
      return;
    }
    setState(() {
      _applying = true;
      _error = null;
    });
    try {
      await widget.onImportAndApply(text);
      if (mounted) {
        Navigator.of(context).pop(true);
      }
    } catch (error) {
      if (mounted) {
        setState(() {
          _error = error.toString();
          _applying = false;
        });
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
                  const Icon(Icons.download, color: AppColors.primaryContainer),
                  const SizedBox(width: AppSpacing.sm),
                  const Expanded(
                    child: Text(
                      AppStrings.editorPresetImportTitle,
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
              const SizedBox(height: AppSpacing.sm),
              const Text(
                AppStrings.editorPresetImportHint,
                style: AppTypography.bodySm,
              ),
              const SizedBox(height: AppSpacing.sm),
              SizedBox(
                height: AppSizes.dialogCodeHeight,
                child: TextField(
                  controller: _jsonController,
                  maxLines: null,
                  expands: true,
                  textAlignVertical: TextAlignVertical.top,
                  style: AppTypography.monoSm.copyWith(
                    color: AppColors.onSurface,
                  ),
                  decoration: cadInputDecoration(
                    hintText: '{"schema_version": 1, "presets": [...]}',
                  ),
                ),
              ),
              if (_error != null) ...[
                const SizedBox(height: AppSpacing.sm),
                Text(
                  _error!,
                  style: AppTypography.bodySm.copyWith(color: AppColors.error),
                ),
              ],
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
                    label: AppStrings.editorPresetImport,
                    icon: Icons.play_arrow,
                    onPressed: _applying ? null : _submit,
                  ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}
