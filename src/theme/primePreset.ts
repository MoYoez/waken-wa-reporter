import Aura from "@primevue/themes/aura";
import { definePreset } from "@primevue/themes";

const OVERLAY_SHADOW = "0 18px 48px rgba(20, 32, 58, 0.16)";
const FLAT_MESSAGE = { borderColor: "transparent", shadow: "none" };
// Toasts float above the surface: one neutral card, tone carried only by the icon.
const NEUTRAL_TOAST = {
  background: "{surface.0}",
  borderColor: "transparent",
  color: "{surface.900}",
  detailColor: "{surface.600}",
  shadow: OVERLAY_SHADOW,
  closeButton: {
    hoverBackground: "{surface.100}",
    focusRing: { color: "{surface.600}", shadow: "none" },
  },
};

export const WakenWaPreset = definePreset(Aura, {
  primitive: {
    sky: {
      50: "#eef4fb",
      100: "#dce8f6",
      200: "#b6cdec",
      300: "#86acdf",
      400: "#5b8bd0",
      500: "#3a6cbe",
      600: "#2755a4",
      700: "#1d4385",
      800: "#163568",
      900: "#122a52",
      950: "#0a1a36",
    },
  },
  semantic: {
    primary: {
      50: "{sky.50}",
      100: "{sky.100}",
      200: "{sky.200}",
      300: "{sky.300}",
      400: "{sky.400}",
      500: "{sky.500}",
      600: "{sky.600}",
      700: "{sky.700}",
      800: "{sky.800}",
      900: "{sky.900}",
      950: "{sky.950}",
    },
    colorScheme: {
      light: {
        surface: {
          0: "#ffffff",
          50: "#f7f8fb",
          100: "#f2f4f8",
          200: "#e7ebf1",
          300: "#c2cad6",
          400: "#9aa4b3",
          500: "#6f7a8a",
          600: "#525c6c",
          700: "#3b4452",
          800: "#2a313c",
          900: "#181d25",
          950: "#0d1118",
        },
        formField: {
          filledBackground: "{surface.100}",
          filledHoverBackground: "{surface.200}",
          filledFocusBackground: "{surface.100}",
          borderColor: "transparent",
          hoverBorderColor: "transparent",
          shadow: "none",
        },
        content: {
          borderColor: "transparent",
        },
        overlay: {
          select: { borderColor: "transparent" },
          popover: { borderColor: "transparent" },
          modal: { borderColor: "transparent" },
        },
      },
    },
    formField: {
      borderRadius: "8px",
    },
    focusRing: {
      width: "2px",
      style: "solid",
      color: "rgba(39, 85, 164, 0.45)",
      offset: "2px",
      shadow: "0 0 0 0.18rem rgba(39, 85, 164, 0.18)",
    },
    overlay: {
      select: { borderRadius: "10px", shadow: OVERLAY_SHADOW },
      popover: { shadow: OVERLAY_SHADOW },
      modal: { borderRadius: "16px", shadow: OVERLAY_SHADOW },
    },
  },
  components: {
    dialog: {
      title: { fontSize: "1.25rem", fontWeight: "500" },
    },
    message: {
      root: { borderRadius: "12px" },
      content: { padding: "0.625rem 0.875rem" },
      text: { fontSize: "0.93rem", fontWeight: "400" },
      colorScheme: {
        light: {
          info: FLAT_MESSAGE,
          success: FLAT_MESSAGE,
          warn: FLAT_MESSAGE,
          error: FLAT_MESSAGE,
          secondary: FLAT_MESSAGE,
        },
      },
    },
    popover: {
      root: {
        background: "{surface.800}",
        borderColor: "{surface.800}",
        color: "{surface.0}",
        borderRadius: "8px",
        gutter: "6px",
        arrowOffset: "0.5rem",
      },
      content: { padding: "0.5rem 0.75rem" },
    },
    tooltip: {
      root: { padding: "0.375rem 0.625rem", borderRadius: "8px" },
      colorScheme: {
        light: {
          root: { background: "{surface.800}" },
        },
      },
    },
    toast: {
      root: { borderRadius: "12px", borderWidth: "0" },
      summary: { fontWeight: "500", fontSize: "0.93rem" },
      detail: { fontWeight: "400", fontSize: "0.86rem" },
      colorScheme: {
        light: {
          root: { blur: "0" },
          info: NEUTRAL_TOAST,
          success: NEUTRAL_TOAST,
          warn: NEUTRAL_TOAST,
          error: NEUTRAL_TOAST,
          secondary: NEUTRAL_TOAST,
        },
      },
    },
  },
});
