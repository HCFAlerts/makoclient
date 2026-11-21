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

	private static final String MODIFIER = "{AttributeName:\"%s\",Name:\"probe\",Amount:%s,Operation:%d,UUIDMost:%dL,UUIDLeast:1L}";

	private static final String[][] TOOLTIP_SAMPLES = {
		{"diamond_sword", "{id:\"minecraft:diamond_sword\",Count:1b,Damage:0s}"},
		{"iron_sword", "{id:\"minecraft:iron_sword\",Count:1b,Damage:0s}"},
		{"golden_sword", "{id:\"minecraft:golden_sword\",Count:1b,Damage:0s}"},
		{"diamond_axe", "{id:\"minecraft:diamond_axe\",Count:1b,Damage:0s}"},
		{"golden_pickaxe", "{id:\"minecraft:golden_pickaxe\",Count:1b,Damage:0s}"},
		{"wooden_shovel", "{id:\"minecraft:wooden_shovel\",Count:1b,Damage:0s}"},
		{"stone_hoe", "{id:\"minecraft:stone_hoe\",Count:1b,Damage:0s}"},
		{"diamond_chestplate", "{id:\"minecraft:diamond_chestplate\",Count:1b,Damage:0s}"},
		{"stone", "{id:\"minecraft:stone\",Count:1b,Damage:0s}"},
		{"custom_modifiers", "{id:\"minecraft:iron_sword\",Count:1b,Damage:0s,tag:{AttributeModifiers:["
			+ String.format(MODIFIER, "generic.attackDamage", "2.5d", 0, 1) + ","
			+ String.format(MODIFIER, "generic.movementSpeed", "0.125d", 1, 2) + ","
			+ String.format(MODIFIER, "generic.maxHealth", "0.333d", 2, 3) + ","
			+ String.format(MODIFIER, "generic.attackDamage", "-1.0d", 0, 4) + ","
			+ String.format(MODIFIER, "generic.attackDamage", "0.0d", 0, 5) + ","
			+ String.format(MODIFIER, "generic.knockbackResistance", "0.125d", 0, 6) + "]}}"},
		{"empty_modifiers", "{id:\"minecraft:iron_sword\",Count:1b,Damage:0s,tag:{AttributeModifiers:[]}}"},
		{"block_lists", "{id:\"minecraft:iron_pickaxe\",Count:1b,Damage:0s,tag:{Unbreakable:1b,"
			+ "CanDestroy:[\"minecraft:stone\",\"dirt\",\"1\",\"minecraft:STONE\",\"redstone_wire\",\"nothing\"],"
			+ "CanPlaceOn:[\"minecraft:wool\",\"planks\"]}}"},
		{"hidden_all", "{id:\"minecraft:iron_pickaxe\",Count:1b,Damage:0s,tag:{HideFlags:30,Unbreakable:1b,"
			+ "CanDestroy:[\"stone\"],CanPlaceOn:[\"dirt\"]}}"},
		{"hidden_attributes", "{id:\"minecraft:iron_pickaxe\",Count:1b,Damage:0s,tag:{HideFlags:2,Unbreakable:1b}}"},
		{"unbreakable_zero", "{id:\"minecraft:iron_pickaxe\",Count:1b,Damage:0s,tag:{Unbreakable:0b}}"},
		{"lore_and_lists", "{id:\"minecraft:iron_sword\",Count:1b,Damage:0s,tag:{display:{Lore:[\"line\"]},"
			+ "ench:[{id:16s,lvl:1s}],CanDestroy:[\"stone\"]}}"},
	};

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
		JsonObject tooltips = new JsonObject();
		for (String[] sample : TOOLTIP_SAMPLES) {
			ItemStack stack;
			try {
				stack = ItemStack.fromNbt(StringNbtReader.parse(sample[1]));
			} catch (NbtException e) {
				throw new IllegalStateException(sample[0], e);
			}
			JsonObject entry = new JsonObject();
			entry.addProperty("slot", Oracle.wire(stack));
			entry.add("tooltip", GSON.toJsonTree(stack.getTooltip(mc.player, false)));
			tooltips.add(sample[0], entry);
		}
		try {
			try (Writer writer = Files.newBufferedWriter(new File(target, "chat-show-item.json").toPath(), StandardCharsets.UTF_8)) {
				GSON.toJson(fixture, writer);
			}
			try (Writer writer = Files.newBufferedWriter(new File(target, "tooltips-189.json").toPath(), StandardCharsets.UTF_8)) {
				GSON.toJson(tooltips, writer);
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
