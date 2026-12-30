// The React half of the registry: maps every DSL `type:` to its component.
// Schemas and defaults live in definitions.ts (pure, browser-free); adding a
// component type means one entry in each.

import React from "react";
import { AudioClipNode, VideoClipNode } from "../components/clips";
import { NodeComponentProps } from "../components/component-props";
import { ContainerNode, GridNode, StackNode } from "../components/containers";
import { ImageNode } from "../components/image/ImageNode";
import { LottieNode } from "../components/LottieNode";
import { ShapeNode } from "../components/shape/ShapeNode";
import { TextNode } from "../components/text/TextNode";

export const components: Record<string, React.FC<NodeComponentProps>> = {
  text: TextNode,
  box: ContainerNode,
  row: ContainerNode,
  column: ContainerNode,
  stack: StackNode,
  grid: GridNode,
  card: ContainerNode,
  banner: ContainerNode,
  badge: ContainerNode,
  shape: ShapeNode,
  image: ImageNode,
  lottie: LottieNode,
  video: VideoClipNode,
  audio: AudioClipNode,
};
