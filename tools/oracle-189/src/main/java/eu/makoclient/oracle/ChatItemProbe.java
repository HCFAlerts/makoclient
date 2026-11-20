package eu.makoclient.oracle;

import com.google.gson.GsonBuilder;
import com.google.gson.Gson;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.File;
import java.io.IOException;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.TreeMap;
import java.util.Map;
import net.minecraft.client.MinecraftClient;
import net.minecraft.enchantment.Enchantment;
import net.minecraft.enchantment.EnchantmentLevelEntry;
import net.minecraft.item.EnchantedBookItem;
import net.minecraft.item.Item;
import net.minecraft.item.ItemStack;
import net.minecraft.nbt.NbtException;
import net.minecraft.nbt.NbtInt;
import net.minecraft.nbt.NbtList;
import net.minecraft.nbt.NbtString;
import net.minecraft.nbt.StringNbtReader;
import net.minecraft.text.Text;

final class ChatItemProbe {
	private static final Gson GSON = new GsonBuilder().disableHtmlEscaping().setPrettyPrinting().create();

	private ChatItemProbe() {
	}

	static void record(MinecraftClient mc) {
		String target = System.getProperty("mako.oracle.chat-item");
		if (target == null) {
			return;
		}
		ItemStack sword = new ItemStack(Item.byRawId(276), 1, 7);
		sword.setCustomName("Harbor Blade");
		sword.addEnchantment(Enchantment.byRawId(16), 3);
		sword.addEnchantment(Enchantment.byRawId(34), 2);
		sword.putSubNbt("HideFlags", new NbtInt(2));
		NbtList lore = new NbtList();
		lore.add(new NbtString("Forged by the tide"));
		lore.add(new NbtString("Keep a \"steady\" hand"));
		sword.getNbt().getCompound("display").put("Lore", lore);
		ItemStack wool = new ItemStack(Item.byRawId(35), 2, 14);
		EnchantedBookItem book = (EnchantedBookItem) Item.byRawId(403);
		ItemStack enchantedBook = book.getAsItemStack(new EnchantmentLevelEntry(Enchantment.byRawId(16), 3));

		JsonObject fixture = new JsonObject();
		add(fixture, "enchanted", sword, mc);
		add(fixture, "variant", wool, mc);
		add(fixture, "book", enchantedBook, mc);
		TreeMap<String, Integer> registry = new TreeMap<>();
		for (Item item : Item.REGISTRY) {
			registry.put(Item.REGISTRY.getIdentifier(item).toString(), Item.getRawId(item));
		}
		try {
			try (Writer writer = Files.newBufferedWriter(new File(target, "chat-show-item.json").toPath(), StandardCharsets.UTF_8)) {
				GSON.toJson(fixture, writer);
			}
			try (Writer writer = Files.newBufferedWriter(new File(target, "item-registry-189.txt").toPath(), StandardCharsets.UTF_8)) {
				for (Map.Entry<String, Integer> item : registry.entrySet()) {
					writer.write(item.getKey() + " " + item.getValue() + "\n");
				}
			}
		} catch (IOException e) {
			throw new IllegalStateException(e);
		}
	}

	private static void add(JsonObject fixture, String key, ItemStack stack, MinecraftClient mc) {
		Text component = stack.toHoverableText();
		String value = component.getStyle().getHoverEvent().getValue().asUnformattedString();
		ItemStack decoded;
		try {
			decoded = ItemStack.fromNbt(StringNbtReader.parse(value));
		} catch (NbtException e) {
			throw new IllegalStateException(e);
		}
		JsonObject sample = new JsonObject();
		sample.add("component", new JsonParser().parse(Text.Serializer.serialize(component)));
		sample.addProperty("slot", Oracle.wire(decoded));
		sample.add("tooltip", GSON.toJsonTree(decoded.getTooltip(mc.player, false)));
		fixture.add(key, sample);
	}
}
