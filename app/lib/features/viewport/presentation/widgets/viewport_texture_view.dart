import 'package:flutter/material.dart';

/// Displays the zero-copy external texture produced by the Rust wgpu renderer.
class ViewportTextureView extends StatelessWidget {
  const ViewportTextureView({
    super.key,
    required this.textureId,
  });

  final int textureId;

  @override
  Widget build(BuildContext context) {
    return Texture(
      textureId: textureId,
      filterQuality: FilterQuality.medium,
    );
  }
}
