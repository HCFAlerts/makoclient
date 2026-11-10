package eu.makoclient.oracle.mixin;

import eu.makoclient.oracle.Oracle;
import net.minecraft.client.MinecraftClient;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(MinecraftClient.class)
public abstract class MinecraftClientMixin {
	@Inject(method = "tick", at = @At("HEAD"))
	private void makoOracleBeforeTick(CallbackInfo ci) {
		Oracle.get().beforeTick((MinecraftClient) (Object) this);
	}

	@Inject(method = "tick", at = @At("TAIL"))
	private void makoOracleAfterTick(CallbackInfo ci) {
		Oracle.get().afterTick((MinecraftClient) (Object) this);
	}
}
