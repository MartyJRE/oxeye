package ninjabrainbot.model.information;

import java.util.Comparator;
import java.util.Optional;

import ninjabrainbot.model.datastate.IDataState;
import ninjabrainbot.model.datastate.calculator.ICalculatorResult;
import ninjabrainbot.model.datastate.common.ResultType;
import ninjabrainbot.util.I18n;

/**
 * Tells which throw the robust model has set aside.
 */
public class SuspectedThrowInformationProvider extends InformationMessageProvider {

	private final IDataState dataState;

	public SuspectedThrowInformationProvider(IDataState dataState) {
		this.dataState = dataState;
		raiseInformationMessageChanged();
		disposeHandler.add(dataState.calculatorResult().subscribe(this::raiseInformationMessageChanged));
		disposeHandler.add(dataState.resultType().subscribe(this::raiseInformationMessageChanged));
	}

	@Override
	protected boolean shouldShowInformationMessage() {
		return dataState.resultType().get() == ResultType.TRIANGULATION && getMostSuspectedThrow().isPresent();
	}

	@Override
	protected InformationMessage getInformationMessage() {
		return new InformationMessage(InformationMessageSeverity.INFO, "SUSPECTED_THROW", I18n.get("information.suspected_throw", getMostSuspectedThrow().orElse(0) + 1));
	}

	private Optional<Integer> getMostSuspectedThrow() {
		ICalculatorResult result = dataState.calculatorResult().get();
		if (result == null)
			return Optional.empty();
		return result.getSuspectedThrows().stream().max(Comparator.comparingDouble(i -> result.getMismeasureProbabilities().get(i).overall));
	}

}
