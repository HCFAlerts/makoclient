package eu.makoclient.oracle;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.Map;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.gui.screen.Screen;
import net.minecraft.client.gui.screen.ingame.CreativeInventoryScreen;
import net.minecraft.client.gui.screen.ingame.HandledScreen;
import net.minecraft.client.gui.widget.TextFieldWidget;
import net.minecraft.item.ItemStack;
import net.minecraft.item.itemgroup.ItemGroup;
import net.minecraft.screen.ScreenHandler;

final class Creative {
	private Creative() {
	}

	private static Field field(String name) throws ReflectiveOperationException {
		Field f = CreativeInventoryScreen.class.getDeclaredField(name);
		f.setAccessible(true);
		return f;
	}

	static void reset(MinecraftClient mc) {
		try {
			field("selectedTab").setInt(null, ItemGroup.BUILDING_BLOCKS.getIndex());
		} catch (ReflectiveOperationException e) {
			throw new IllegalStateException(e);
		}
		ScreenHandler handler = mc.player.playerScreenHandler;
		for (int i = 0; i < handler.slots.size(); i++) {
			ItemStack stack = handler.slots.get(i).getStack();
			handler.trackedStacks.set(i, stack == null ? null : stack.copy());
		}
	}

	static void scroll(HandledScreen screen, float to) {
		if (!(screen instanceof CreativeInventoryScreen)) {
			throw new IllegalStateException("scroll needs the creative screen");
		}
		try {
			field("scrollPosition").setFloat(screen, to);
			Method scroll = screen.screenHandler.getClass().getMethod("scrollItems", float.class);
			scroll.setAccessible(true);
			scroll.invoke(screen.screenHandler, to);
		} catch (ReflectiveOperationException e) {
			throw new IllegalStateException(e);
		}
	}

	static void state(Screen screen, Map<String, Object> ui) {
		if (!(screen instanceof CreativeInventoryScreen)) {
			return;
		}
		CreativeInventoryScreen creative = (CreativeInventoryScreen) screen;
		try {
			ui.put("tab", creative.getSelectedTab());
			ui.put("scroll", Integer.toHexString(Float.floatToRawIntBits(field("scrollPosition").getFloat(screen))));
			TextFieldWidget search = (TextFieldWidget) field("searchField").get(screen);
			ui.put("search", search.getText());
		} catch (ReflectiveOperationException e) {
			throw new IllegalStateException(e);
		}
	}
}
