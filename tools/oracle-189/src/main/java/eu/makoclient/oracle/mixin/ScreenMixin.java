package eu.makoclient.oracle.mixin;

import eu.makoclient.oracle.Oracle;
import net.minecraft.client.gui.screen.Screen;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(Screen.class)
public abstract class ScreenMixin {
	@Inject(method = "handleInput", at = @At("HEAD"), cancellable = true)
	private void makoOracleInput(CallbackInfo ci) {
		if (Oracle.get().screenInput((Screen) (Object) this)) {
			ci.cancel();
		}
	}

	@Inject(method = "hasShiftDown", at = @At("HEAD"), cancellable = true)
	private static void makoOracleShift(CallbackInfoReturnable<Boolean> cir) {
		Boolean value = Oracle.get().shiftOverride();
		if (value != null) {
			cir.setReturnValue(value);
		}
	}

	@Inject(method = "hasControlDown", at = @At("HEAD"), cancellable = true)
	private static void makoOracleControl(CallbackInfoReturnable<Boolean> cir) {
		Boolean value = Oracle.get().controlOverride();
		if (value != null) {
			cir.setReturnValue(value);
		}
	}
}
