package eu.makoclient.oracle.mixin;

import net.minecraft.client.gui.screen.ingame.HandledScreen;
import net.minecraft.inventory.slot.Slot;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Accessor;
import org.spongepowered.asm.mixin.gen.Invoker;

@Mixin(HandledScreen.class)
public interface HandledScreenAccessor {
	@Accessor("x")
	int makoX();

	@Accessor("y")
	int makoY();

	@Accessor("backgroundWidth")
	int makoWidth();

	@Accessor("backgroundHeight")
	int makoHeight();

	@Accessor("focusedSlot")
	void makoFocus(Slot slot);

	@Invoker("mouseClicked")
	void makoClicked(int x, int y, int button);

	@Invoker("mouseDragged")
	void makoDragged(int x, int y, int button, long time);

	@Invoker("mouseReleased")
	void makoReleased(int x, int y, int button);

	@Invoker("keyPressed")
	void makoKey(char ch, int code);
}
