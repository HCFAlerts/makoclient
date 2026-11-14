package eu.makoclient.oracle;

import com.google.gson.GsonBuilder;
import java.io.File;
import java.io.IOException;
import java.io.Writer;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.gui.screen.ingame.CreativeInventoryScreen;
import net.minecraft.client.gui.screen.ingame.HandledScreen;
import net.minecraft.client.gui.widget.TextFieldWidget;
import net.minecraft.inventory.slot.Slot;
import net.minecraft.item.Item;
import net.minecraft.item.ItemStack;
import net.minecraft.item.itemgroup.ItemGroup;
import net.minecraft.recipe.RecipeDispatcher;
import net.minecraft.recipe.RecipeType;
import net.minecraft.recipe.ShapedRecipeType;
import net.minecraft.recipe.ShapelessRecipeType;
import net.minecraft.world.level.LevelInfo;

final class Dump {
	private static final String[] QUERIES = {"wool", "sword", "red", "potion", "ench", "stone", "zzz", "b"};

	private Dump() {
	}

	static String target() {
		return System.getProperty("mako.oracle.dump");
	}

	static void run(MinecraftClient mc) {
		Map<String, Object> out = new LinkedHashMap<>();
		out.put("version", "1.8.9");
		out.put("recipes", recipes());
		try {
			out.put("creative", creative(mc));
		} catch (ReflectiveOperationException e) {
			throw new IllegalStateException(e);
		}
		File file = new File(target());
		try (Writer writer = Files.newBufferedWriter(file.toPath(), StandardCharsets.UTF_8)) {
			new GsonBuilder().disableHtmlEscaping().create().toJson(out, writer);
		} catch (IOException e) {
			throw new IllegalStateException(e);
		}
		System.out.println("[mako-oracle] dump written to " + file);
	}

	private static Map<String, Object> stack(ItemStack stack) {
		if (stack == null) {
			return null;
		}
		Map<String, Object> s = new LinkedHashMap<>();
		s.put("item", Item.getRawId(stack.getItem()));
		s.put("count", stack.count);
		s.put("damage", stack.getData());
		if (stack.hasNbt()) {
			s.put("nbt", stack.getNbt().toString());
			s.put("wire", Oracle.wire(stack));
		}
		return s;
	}

	private static Object field(Object owner, Class<?> type, String name) throws ReflectiveOperationException {
		Field f = type.getDeclaredField(name);
		f.setAccessible(true);
		return f.get(owner);
	}

	private static List<Object> recipes() {
		List<Object> list = new ArrayList<>();
		for (RecipeType recipe : RecipeDispatcher.getInstance().getAllRecipes()) {
			Map<String, Object> r = new LinkedHashMap<>();
			try {
				if (recipe instanceof ShapedRecipeType) {
					r.put("kind", "shaped");
					r.put("width", field(recipe, ShapedRecipeType.class, "width"));
					r.put("height", field(recipe, ShapedRecipeType.class, "height"));
					List<Object> inputs = new ArrayList<>();
					for (ItemStack s : (ItemStack[]) field(recipe, ShapedRecipeType.class, "ingredients")) {
						inputs.add(stack(s));
					}
					r.put("inputs", inputs);
					r.put("copy_nbt", field(recipe, ShapedRecipeType.class, "copyIngredientsNbt"));
				} else if (recipe instanceof ShapelessRecipeType) {
					r.put("kind", "shapeless");
					List<Object> inputs = new ArrayList<>();
					@SuppressWarnings("unchecked")
					List<ItemStack> stacks = (List<ItemStack>) field(recipe, ShapelessRecipeType.class, "stacks");
					for (ItemStack s : stacks) {
						inputs.add(stack(s));
					}
					r.put("inputs", inputs);
				} else {
					r.put("kind", "special");
					r.put("class", recipe.getClass().getName());
				}
			} catch (ReflectiveOperationException e) {
				throw new IllegalStateException(e);
			}
			r.put("output", stack(recipe.getOutput()));
			r.put("size", recipe.getSize());
			list.add(r);
		}
		return list;
	}

	private static List<Object> slots(HandledScreen screen) {
		List<Object> positions = new ArrayList<>();
		for (Slot slot : screen.screenHandler.slots) {
			positions.add(Arrays.asList(slot.x, slot.y));
		}
		return positions;
	}

	private static List<Object> items(CreativeInventoryScreen screen) throws ReflectiveOperationException {
		Field f = screen.screenHandler.getClass().getField("itemList");
		@SuppressWarnings("unchecked")
		List<ItemStack> stacks = (List<ItemStack>) f.get(screen.screenHandler);
		List<Object> list = new ArrayList<>();
		for (ItemStack s : stacks) {
			list.add(stack(s));
		}
		return list;
	}

	private static List<Object> tooltips(MinecraftClient mc, CreativeInventoryScreen screen) throws ReflectiveOperationException {
		Field f = screen.screenHandler.getClass().getField("itemList");
		@SuppressWarnings("unchecked")
		List<ItemStack> stacks = (List<ItemStack>) f.get(screen.screenHandler);
		List<Object> list = new ArrayList<>();
		for (ItemStack s : stacks) {
			list.add(s.getTooltip(mc.player, false));
		}
		return list;
	}

	private static Map<String, Object> creative(MinecraftClient mc) throws ReflectiveOperationException {
		mc.interactionManager.setGameMode(LevelInfo.GameMode.CREATIVE);
		CreativeInventoryScreen screen = new CreativeInventoryScreen(mc.player);
		mc.setScreen(screen);
		Method select = CreativeInventoryScreen.class.getDeclaredMethod("setSelectedTab", ItemGroup.class);
		select.setAccessible(true);
		Method search = CreativeInventoryScreen.class.getDeclaredMethod("search");
		search.setAccessible(true);
		Field fieldText = CreativeInventoryScreen.class.getDeclaredField("searchField");
		fieldText.setAccessible(true);
		Map<String, Object> creative = new LinkedHashMap<>();
		List<Object> tabs = new ArrayList<>();
		for (ItemGroup group : ItemGroup.itemGroups) {
			if (group == null) {
				continue;
			}
			select.invoke(screen, group);
			Map<String, Object> tab = new LinkedHashMap<>();
			tab.put("index", group.getIndex());
			tab.put("id", group.getId());
			tab.put("key", group.getTranslationKey());
			tab.put("icon", stack(group.getIcon()));
			tab.put("column", group.getColumn());
			tab.put("top", group.isTopRow());
			tab.put("scrollbar", group.hasScrollbar());
			tab.put("tooltip", group.hasTooltip());
			tab.put("texture", group.getTexture());
			tab.put("items", group == ItemGroup.INVENTORY ? null : items(screen));
			if (group == ItemGroup.SEARCH) {
				tab.put("tooltips", tooltips(mc, screen));
			}
			tab.put("slots", slots(screen));
			tabs.add(tab);
		}
		creative.put("tabs", tabs);
		select.invoke(screen, ItemGroup.SEARCH);
		TextFieldWidget text = (TextFieldWidget) fieldText.get(screen);
		Map<String, Object> searches = new LinkedHashMap<>();
		for (String query : QUERIES) {
			text.setText(query);
			search.invoke(screen);
			searches.put(query, items(screen));
		}
		creative.put("searches", searches);
		mc.setScreen(null);
		return creative;
	}
}
